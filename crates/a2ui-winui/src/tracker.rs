//! Event handlers the .NET garbage collector can see through.
//!
//! A renderer holds its hosts' event handlers. When the host is .NET, a handler is a managed
//! delegate, and one that captures the renderer (`renderer.ClientMessage += (s, e) => …renderer…`)
//! makes a cycle the collector cannot see: the renderer holds the delegate's COM wrapper, which
//! roots the delegate, which holds the renderer's wrapper.
//!
//! XAML solves this for its own objects with reference tracking, and lends the solution to types
//! derived from its `DependencyObject`: such an object keeps references in tracker handles of its
//! XAML base (`ITrackerOwner`), and XAML reports them to the collector as references of the object.
//! The renderer is such a type (it composes a `DependencyObject`, and implements
//! `IReferenceTrackerExtension` to tell XAML its reference count is the real one), and keeps its
//! handlers in tracker handles (`TrackedEvent`). A handler added on another thread, or when there
//! is no owner, is held strongly as before.
//!
//! Tracker handles are XAML API, usable on the owner's thread only. A handler removed on another
//! thread (a view released by a .NET finalizer revokes its handlers) leaves the event at once; its
//! handle is deleted the next time the event is used on the owner's thread, or with the owner.
//!
//! The renderer's elements are held the same way (`Tracked`): a host control in a surface whose
//! handler holds the host's page, which holds the renderer, is then a cycle the collector sees
//! (renderer → its elements → the control → the handler → the page → the renderer). For that,
//! nothing native may hold an element strongly: XAML keeps an element natively held alive, and
//! everything it references with it.

use std::ffi::c_void;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use windows_core::{AgileReference, IUnknown, Interface, Result};
use winui_bindings::Windows::Win32::{ITrackerOwner, TrackerHandle};

/// Writes a line to the file named by `A2UI_WINUI_TRACE` (with the `trace` feature only).
#[cfg(feature = "trace")]
pub(crate) fn trace(line: impl FnOnce() -> String) {
    use std::io::Write;
    let Some(path) = std::env::var_os("A2UI_WINUI_TRACE") else { return };
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "[{:?}] {}", std::thread::current().id(), line());
    }
}

#[cfg(not(feature = "trace"))]
#[inline(always)]
pub(crate) fn trace(_: impl FnOnce() -> String) {}

/// An event whose handlers live in tracker handles of the object's XAML base, when it has one.
pub struct TrackedEvent<T: Interface> {
    entries: Mutex<Vec<(i64, Slot<T>)>>,
    /// Handles of handlers removed off the owner's thread, to delete on it.
    orphans: Mutex<Vec<usize>>,
    _delegate: PhantomData<T>,
}

// SAFETY: tracker handles are used only on the owner's thread (`call`, `remove` and `clear` get
// the owner from the caller, who is on it); the other delegates are agile or agile references.
unsafe impl<T: Interface> Send for TrackedEvent<T> {}
unsafe impl<T: Interface> Sync for TrackedEvent<T> {}

enum Slot<T: Interface> {
    /// A tracker handle of the owner (its address), holding the delegate.
    Tracked(usize),
    /// An agile delegate, held strongly.
    Direct(T),
    /// A delegate bound to its apartment, held strongly through an agile reference.
    Indirect(AgileReference<T>),
}

static NEXT_TOKEN: AtomicI64 = AtomicI64::new(1);

impl<T: Interface> Default for TrackedEvent<T> {
    fn default() -> Self {
        Self { entries: Mutex::new(Vec::new()), orphans: Mutex::new(Vec::new()), _delegate: PhantomData }
    }
}

impl<T: Interface> TrackedEvent<T> {
    /// Adds `delegate`, in a tracker handle of `owner` (`None` when the caller is not on the
    /// owner's thread, or there is none).
    pub fn add(&self, owner: Option<&ITrackerOwner>, delegate: &T) -> Result<i64> {
        self.delete_orphans(owner);
        let slot = match owner {
            Some(owner) => unsafe {
                let handle = owner.CreateTrackerHandle()?;
                if let Err(e) = owner.SetTrackerValue(handle, &delegate.cast::<IUnknown>()?).ok() {
                    let _ = owner.DeleteTrackerHandle(handle);
                    return Err(e);
                }
                Slot::Tracked(handle.0 as usize)
            },
            None if delegate.cast::<IAgileObject>().is_ok() => Slot::Direct(delegate.clone()),
            None => Slot::Indirect(AgileReference::new(delegate)?),
        };
        let token = NEXT_TOKEN.fetch_add(1, Ordering::Relaxed);
        trace(|| format!("add {token} tracked={}", matches!(slot, Slot::Tracked(_))));
        self.entries.lock().unwrap().push((token, slot));
        Ok(token)
    }

    /// Removes the delegate of `token`; `owner` as for `add`.
    pub fn remove(&self, owner: Option<&ITrackerOwner>, token: i64) {
        let removed = {
            let mut entries = self.entries.lock().unwrap();
            entries.iter().position(|(t, _)| *t == token).map(|i| entries.remove(i).1)
        };
        // Released after the lock: a release may run .NET code that calls back.
        if let Some(slot) = removed {
            self.release(owner, slot);
        }
        self.delete_orphans(owner);
    }

    pub fn clear(&self, owner: Option<&ITrackerOwner>) {
        let removed = std::mem::take(&mut *self.entries.lock().unwrap());
        for (_, slot) in removed {
            self.release(owner, slot);
        }
        self.delete_orphans(owner);
    }

    /// Releases a slot. Without the owner at hand, a tracker handle waits in `orphans`.
    fn release(&self, owner: Option<&ITrackerOwner>, slot: Slot<T>) {
        if let Slot::Tracked(handle) = slot {
            match owner {
                Some(owner) => delete(owner, handle),
                None => {
                    trace(|| "handler removed off its thread".into());
                    self.orphans.lock().unwrap().push(handle)
                }
            }
        }
    }

    /// Deletes the handles of handlers removed off the owner's thread.
    pub fn delete_orphans(&self, owner: Option<&ITrackerOwner>) {
        let Some(owner) = owner else { return };
        let orphans = std::mem::take(&mut *self.orphans.lock().unwrap());
        if !orphans.is_empty() {
            trace(|| format!("{} handles of handlers removed off the thread deleted", orphans.len()));
        }
        for handle in orphans {
            delete(owner, handle);
        }
    }

    /// Calls `f` with each delegate; `owner` as for `add`. Delegates whose host is gone (or that
    /// the collector took) are removed.
    pub fn call(&self, owner: Option<&ITrackerOwner>, mut f: impl FnMut(&T) -> Result<()>) {
        self.delete_orphans(owner);
        enum Call<T: Interface> {
            Direct(T),
            Indirect(AgileReference<T>),
            Gone,
        }
        let calls: Vec<(i64, Call<T>)> = self
            .entries
            .lock()
            .unwrap()
            .iter()
            .map(|(token, slot)| {
                let call = match slot {
                    Slot::Tracked(handle) => owner
                        .and_then(|owner| {
                            let mut value = None;
                            let found = unsafe { owner.TryGetSafeTrackerValue(TrackerHandle(*handle as *mut _), &mut value) };
                            if found.0 != 0 { value } else { None }
                        })
                        .and_then(|value| value.cast::<T>().ok())
                        .map_or(Call::Gone, Call::Direct),
                    Slot::Direct(delegate) => Call::Direct(delegate.clone()),
                    Slot::Indirect(delegate) => Call::Indirect(delegate.clone()),
                };
                (*token, call)
            })
            .collect();
        for (token, call) in calls {
            let result = match call {
                Call::Direct(delegate) => f(&delegate),
                Call::Indirect(delegate) => delegate.resolve().and_then(|d| f(&d)),
                // Without the owner (another thread) a tracked delegate is skipped, not removed.
                Call::Gone if owner.is_none() => Ok(()),
                Call::Gone => {
                    trace(|| format!("gone {token}"));
                    Err(windows_core::HRESULT(RPC_E_DISCONNECTED).into())
                }
            };
            if let Err(error) = result
                && matches!(error.code().0, RPC_E_DISCONNECTED | RPC_E_SERVER_UNAVAILABLE | JSCRIPT_E_CANTEXECUTE)
            {
                self.remove(owner, token);
            }
        }
    }
}

const RPC_E_DISCONNECTED: i32 = 0x80010108_u32 as i32;
const RPC_E_SERVER_UNAVAILABLE: i32 = 0x800706BA_u32 as i32;
const JSCRIPT_E_CANTEXECUTE: i32 = 0x89020001_u32 as i32;

/// Empties and deletes a tracker handle of `owner`.
fn delete(owner: &ITrackerOwner, handle: usize) {
    unsafe {
        let _ = owner.SetTrackerValue(TrackerHandle(handle as *mut _), None::<&IUnknown>);
        let _ = owner.DeleteTrackerHandle(TrackerHandle(handle as *mut _));
    }
}

windows_core::imp::define_interface!(IAgileObject, IAgileObject_Vtbl, 0x94ea2b94_e9cc_49e0_c0ff_ee64ca8f5b90);
windows_core::imp::interface_hierarchy!(IAgileObject, IUnknown);
#[repr(C)]
#[doc(hidden)]
pub struct IAgileObject_Vtbl {
    base__: windows_core::IUnknown_Vtbl,
}

/// The renderer's XAML base, owner of the tracker handles its state keeps elements in. Held
/// without a reference: the state lives inside the renderer, and a reference would keep the
/// renderer alive (natively, out of the collector's sight). `alive` turns false when the renderer
/// goes; its base, and so its handles, are gone then.
pub struct Owner {
    raw: *mut c_void,
    alive: AtomicBool,
}

// SAFETY: the pointer is used on the owner's (UI) thread only, while `alive`.
unsafe impl Send for Owner {}
unsafe impl Sync for Owner {}

impl Owner {
    /// The tracker owner `owner` (the renderer's base), not referenced.
    pub fn new(owner: &ITrackerOwner) -> Arc<Self> {
        Arc::new(Self { raw: owner.as_raw(), alive: AtomicBool::new(true) })
    }

    /// The renderer is gone (its base released): handles are not touched any more.
    pub fn release(&self) {
        self.alive.store(false, Ordering::Release);
    }

    fn get(&self) -> Option<&ITrackerOwner> {
        // SAFETY: the base lives as long as the renderer, which `alive` says is there.
        self.alive.load(Ordering::Acquire).then(|| unsafe { ITrackerOwner::from_raw_borrowed(&self.raw) }).flatten()
    }
}

/// A XAML object the renderer's state keeps, held in a tracker handle of the renderer's base (or
/// strongly without an owner). It lives as long as it would with a strong reference, but the
/// reference is the renderer's in XAML's eyes (see the module documentation).
pub struct Tracked<T: Interface> {
    held: Held<T>,
    /// The object's identity (its `IUnknown`), to compare without getting it.
    id: usize,
}

enum Held<T: Interface> {
    Handle { owner: Arc<Owner>, handle: usize },
    Strong(T),
}

// SAFETY: tracked values are XAML objects of the owner's thread, used there only.
unsafe impl<T: Interface> Send for Tracked<T> {}
unsafe impl<T: Interface> Sync for Tracked<T> {}

impl<T: Interface> Tracked<T> {
    pub fn new(owner: Option<&Arc<Owner>>, value: &T) -> Result<Self> {
        let id = value.cast::<IUnknown>()?.as_raw() as usize;
        let held = match owner.and_then(|o| Some((o, o.get()?))) {
            Some((owner, tracker)) => unsafe {
                let handle = tracker.CreateTrackerHandle()?;
                if let Err(e) = tracker.SetTrackerValue(handle, &value.cast::<IUnknown>()?).ok() {
                    let _ = tracker.DeleteTrackerHandle(handle);
                    return Err(e);
                }
                Held::Handle { owner: owner.clone(), handle: handle.0 as usize }
            },
            None => Held::Strong(value.clone()),
        };
        Ok(Self { held, id })
    }

    /// The object; an error once the renderer is gone.
    pub fn get(&self) -> Result<T> {
        match &self.held {
            Held::Strong(value) => Ok(value.clone()),
            Held::Handle { owner, handle } => {
                let tracker = owner.get().ok_or_else(gone)?;
                let mut value = None;
                let found = unsafe { tracker.TryGetSafeTrackerValue(TrackerHandle(*handle as *mut _), &mut value) };
                match value {
                    Some(value) if found.0 != 0 => value.cast(),
                    _ => Err(gone()),
                }
            }
        }
    }

    /// Whether this is `other`.
    pub fn is(&self, other: &impl Interface) -> bool {
        other.cast::<IUnknown>().is_ok_and(|o| o.as_raw() as usize == self.id)
    }

    /// Whether both hold the same object.
    pub fn same(&self, other: &Tracked<T>) -> bool {
        self.id == other.id
    }
}

impl<T: Interface> Drop for Tracked<T> {
    fn drop(&mut self) {
        if let Held::Handle { owner, handle } = &self.held
            && let Some(tracker) = owner.get()
        {
            delete(tracker, *handle);
        }
    }
}

fn gone() -> windows_core::Error {
    const RO_E_CLOSED: i32 = 0x80000013_u32 as i32;
    windows_core::Error::new(windows_core::HRESULT(RO_E_CLOSED), "the renderer is gone")
}

/// Keeps an event registration for as long as its source lives, without holding the source (a
/// revoker would, natively). For handlers that hold nothing of the source and need no removal.
pub fn keep(revoker: windows_core::EventRevoker) {
    let _ = revoker.into_token();
}
