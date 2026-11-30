//! The .NET COM identity of composed classes when a2ui is compiled to IL (`target_env = "dotnet"`).
//!
//! XAML composes the renderer's classes: the Rust object is the outer, XAML the inner. During a
//! garbage collection's reference-tracker walk XAML reads the outer's reference count with
//! `AddRef`/`Release`; compiled to IL, the Rust `IUnknown` is managed code, which cannot run then.
//! So the outer XAML sees is a .NET `ComWrappers` wrapper of a managed object (`RustComIdentity`
//! in `dotnet/A2ui.WinUI.Interop`), whose `IUnknown` and `IReferenceTrackerTarget` are the
//! runtime's native code. The Rust object's own count stays at 1, owned by that managed object,
//! which frees it from its finalizer; every `AddRef`/`Release` of the Rust object counts on the
//! wrapper (see `a2ui-implement`, the `A2UI DOTNET` items). Other interfaces are answered by the
//! Rust object through `ICustomQueryInterface`. See
//! `docs/superpowers/specs/2026-11-30-dotnet-il-identity-design.md`.

use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering};

use windows_core::{GUID, HRESULT, IInspectable, IUnknown, IUnknownImpl, IUnknown_Vtbl, Interface};

/// `IReferenceTrackerTarget`, which the wrapper implements itself.
const IREFERENCE_TRACKER_TARGET: GUID = GUID::from_u128(0x64bd43f8_bfee_4ec4_b7eb_2935158dae21);
const E_NOINTERFACE: HRESULT = HRESULT(0x80004002_u32 as i32);

/// The identity slot of a generated `Foo_Impl` (implemented by `a2ui-implement` for every type).
pub trait HasIdentity {
    /// The wrapper IUnknown of a composed object, or null.
    fn dotnet_identity(&self) -> &AtomicPtr<c_void>;
}

unsafe extern "C" {
    /// Implemented by the IL assembly (`a2ui-winui-il`): the IUnknown of a new wrapper (one
    /// reference, the caller's) for a managed object holding `identity` and the two callbacks.
    fn a2ui_dotnet_identity_create(identity: *mut c_void, qi: usize, destroy: usize) -> *mut c_void;
}

unsafe fn vtable(wrapper: *mut c_void) -> &'static IUnknown_Vtbl {
    unsafe { &**(wrapper as *mut *const IUnknown_Vtbl) }
}

/// `AddRef` on the wrapper.
///
/// # Safety
/// `wrapper` is a live wrapper IUnknown.
pub unsafe fn add_ref(wrapper: *mut c_void) -> u32 {
    unsafe { (vtable(wrapper).AddRef)(wrapper) }
}

/// `Release` on the wrapper.
///
/// # Safety
/// `wrapper` is a live wrapper IUnknown holding a reference.
pub unsafe fn release(wrapper: *mut c_void) -> u32 {
    unsafe { (vtable(wrapper).Release)(wrapper) }
}

/// `QueryInterface` on the wrapper.
///
/// # Safety
/// `wrapper` is a live wrapper IUnknown; `interface` is writable.
pub unsafe fn query(wrapper: *mut c_void, iid: *const GUID, interface: *mut *mut c_void) -> HRESULT {
    unsafe { (vtable(wrapper).QueryInterface)(wrapper, iid, interface) }
}

/// The object of type `T` (a generated `Foo_Impl`) whose `identity` field is at `identity`.
unsafe fn object<T>(identity: *mut c_void) -> *mut T {
    // `base` (one pointer) precedes `identity` at the start of every generated `Foo_Impl`.
    unsafe { (identity as *mut *mut c_void).sub(1) as *mut T }
}

/// Ends the process: a composed object whose ownership is half moved to .NET cannot be unwound.
fn abort(message: &str) -> ! {
    eprintln!("a2ui: {message}");
    std::process::abort()
}

/// The wrapper's `ICustomQueryInterface`: the Rust object's own interfaces and its XAML base.
/// IUnknown, IInspectable and IReferenceTrackerTarget belong to the wrapper (`ComWrappers` asks
/// `ICustomQueryInterface` first; answering them here would recurse).
unsafe extern "system" fn identity_qi<T: IUnknownImpl>(identity: *mut c_void, iid: *const GUID, interface: *mut *mut c_void) -> HRESULT {
    unsafe {
        let id = *iid;
        // windows-rs's private dynamic-cast IID writes a fat `&dyn Any`, not an interface pointer: it
        // must never reach a COM caller (the wrapper's slot is one pointer wide).
        if id == IUnknown::IID || id == IInspectable::IID || id == IREFERENCE_TRACKER_TARGET || id == windows_core::DYNAMIC_CAST_IID {
            *interface = std::ptr::null_mut();
            return E_NOINTERFACE;
        }
        (*object::<T>(identity)).QueryInterface(iid, interface)
    }
}

/// The wrapper's finalizer: frees the Rust object. It runs on the .NET finalizer thread, which a2ui
/// already allows (`on_thread` moves thread-affine state to its UI thread).
unsafe extern "system" fn identity_destroy<T: IUnknownImpl + HasIdentity>(identity: *mut c_void) {
    unsafe {
        let object = object::<T>(identity);
        // The wrapper may already be gone (its memory is freed with the managed object): from here
        // on, references taken while the object is dropped count on the Rust count, which is at 1.
        (*object).dotnet_identity().store(std::ptr::null_mut(), Ordering::Release);
        drop(windows_core::imp::box_from_raw(object))
    }
}

/// Gives the freshly composed object at `identity` its .NET identity, recorded in its slot, and
/// returns the identity's IInspectable (the outer to hand XAML). The object's reference moves to
/// the identity's managed object.
///
/// # Safety
/// `identity` is the `identity` field of a boxed `T`, with one reference the caller gives up.
pub unsafe fn attach<T: IUnknownImpl + HasIdentity>(identity: *mut c_void) -> IInspectable {
    unsafe {
        let qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT = identity_qi::<T>;
        let destroy: unsafe extern "system" fn(*mut c_void) = identity_destroy::<T>;
        let slot = (*object::<T>(identity)).dotnet_identity();
        let wrapper = a2ui_dotnet_identity_create(identity, qi as usize, destroy as usize);
        // Once the managed identity exists it owns the object (its finalizer frees it), so a failure
        // from here cannot unwind: the caller's reference would free the object a second time.
        if wrapper.is_null() {
            abort("no .NET identity for a composed object");
        }
        let mut inspectable = std::ptr::null_mut();
        if query(wrapper, &IInspectable::IID, &mut inspectable).is_err() {
            abort("the .NET identity of a composed object has no IInspectable");
        }
        slot.store(wrapper, Ordering::Release);
        // The object keeps the wrapper alive through its own references (all counted on it), not
        // through this creation reference.
        release(wrapper);
        IInspectable::from_raw(inspectable)
    }
}
