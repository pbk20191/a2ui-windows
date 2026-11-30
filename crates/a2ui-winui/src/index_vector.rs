//! The items of a List's repeater: the indices `0..n`, computed on demand instead of stored.
//!
//! The repeater only needs the item count, an item by index (handed back to the element factory)
//! and change notifications. A stored vector would box every index of a long data list; this
//! one keeps the count, and tells the repeater what changed at the end, or that every item did.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use windows_collections::{
    CollectionChange, IIterable, IIterable_Impl, IIterator, IIterator_Impl, IObservableVector, IObservableVector_Impl,
    IVector, IVectorChangedEventArgs, IVectorChangedEventArgs_Impl, IVectorView, IVector_Impl, VectorChangedEventHandler,
};
use windows_core::{implement, ComObject, Event, IInspectable, IUnknownImpl, Interface, Ref, Result, HRESULT};

const E_BOUNDS: HRESULT = HRESULT(0x8000000B_u32 as i32);
const E_ILLEGAL_METHOD_CALL: HRESULT = HRESULT(0x8000000E_u32 as i32);

/// The indices `0..len`, as an observable vector the List changes and the repeater reads.
#[implement(IObservableVector<IInspectable>, IVector<IInspectable>, IIterable<IInspectable>)]
pub struct IndexVector {
    len: AtomicU32,
    handlers: Event<VectorChangedEventHandler<IInspectable>>,
}

impl IndexVector {
    pub fn new() -> ComObject<Self> {
        ComObject::new(Self { len: AtomicU32::new(0), handlers: Event::new() })
    }
}

/// Item `index`: the index itself, boxed.
fn item(index: u32) -> Result<IInspectable> {
    windows_reference::IReference::<i32>::from(index as i32).cast()
}

impl IndexVector_Impl {
    pub fn len(&self) -> usize {
        self.len.load(Ordering::Relaxed) as usize
    }

    /// Makes the count `len`, adding or removing items at the end.
    pub fn resize(&self, len: usize) {
        let len = len as u32;
        let mut current = self.len.load(Ordering::Relaxed);
        while current < len {
            self.len.store(current + 1, Ordering::Relaxed);
            self.changed(CollectionChange::ItemInserted, current);
            current += 1;
        }
        while current > len {
            current -= 1;
            self.len.store(current, Ordering::Relaxed);
            self.changed(CollectionChange::ItemRemoved, current);
        }
    }

    /// Tells the repeater that every item changed: it gives back what it shows and asks again.
    pub fn reset(&self) {
        self.changed(CollectionChange::Reset, 0);
    }

    fn changed(&self, change: CollectionChange, index: u32) {
        let sender: IObservableVector<IInspectable> = self.to_interface();
        let args: IVectorChangedEventArgs = ComObject::new(Changed { change, index }).into_interface();
        self.handlers.call(|handler| handler.Invoke(&sender, &args));
    }
}

impl IObservableVector_Impl<IInspectable> for IndexVector_Impl {
    fn VectorChanged(&self, handler: Ref<VectorChangedEventHandler<IInspectable>>) -> Result<i64> {
        self.handlers.add(handler.ok()?)
    }

    fn RemoveVectorChanged(&self, token: i64) -> Result<()> {
        self.handlers.remove(token);
        Ok(())
    }
}

impl IVector_Impl<IInspectable> for IndexVector_Impl {
    fn GetAt(&self, index: u32) -> Result<IInspectable> {
        if (index as usize) < self.len() { item(index) } else { Err(E_BOUNDS.into()) }
    }

    fn Size(&self) -> Result<u32> {
        Ok(self.len() as u32)
    }

    fn GetView(&self) -> Result<IVectorView<IInspectable>> {
        let items: Vec<Option<IInspectable>> = (0..self.len() as u32).map(|i| item(i).map(Some)).collect::<Result<_>>()?;
        Ok(IVectorView::from(items))
    }

    fn IndexOf(&self, value: Ref<IInspectable>, result: &mut u32) -> Result<bool> {
        let index = value.as_ref().and_then(|v| v.cast::<windows_reference::IReference<i32>>().ok()).and_then(|v| v.Value().ok());
        match index.filter(|i| *i >= 0 && (*i as usize) < self.len()) {
            Some(index) => {
                *result = index as u32;
                Ok(true)
            }
            None => {
                *result = 0;
                Ok(false)
            }
        }
    }

    // The List changes the items (`resize`, `reset`); the repeater only reads them.
    fn SetAt(&self, _: u32, _: Ref<IInspectable>) -> Result<()> {
        Err(E_ILLEGAL_METHOD_CALL.into())
    }

    fn InsertAt(&self, _: u32, _: Ref<IInspectable>) -> Result<()> {
        Err(E_ILLEGAL_METHOD_CALL.into())
    }

    fn RemoveAt(&self, _: u32) -> Result<()> {
        Err(E_ILLEGAL_METHOD_CALL.into())
    }

    fn Append(&self, _: Ref<IInspectable>) -> Result<()> {
        Err(E_ILLEGAL_METHOD_CALL.into())
    }

    fn RemoveAtEnd(&self) -> Result<()> {
        Err(E_ILLEGAL_METHOD_CALL.into())
    }

    fn Clear(&self) -> Result<()> {
        Err(E_ILLEGAL_METHOD_CALL.into())
    }

    fn GetMany(&self, start: u32, items: &mut [Option<IInspectable>]) -> Result<u32> {
        let end = (self.len() as u32).min(start.saturating_add(items.len() as u32));
        for (slot, index) in items.iter_mut().zip(start..end) {
            *slot = Some(item(index)?);
        }
        Ok(end.saturating_sub(start))
    }

    fn ReplaceAll(&self, _: &[Option<IInspectable>]) -> Result<()> {
        Err(E_ILLEGAL_METHOD_CALL.into())
    }
}

impl IIterable_Impl<IInspectable> for IndexVector_Impl {
    fn First(&self) -> Result<IIterator<IInspectable>> {
        Ok(ComObject::new(Iter { owner: self.to_object(), current: AtomicUsize::new(0) }).into_interface())
    }
}

#[implement(IIterator<IInspectable>)]
struct Iter {
    owner: ComObject<IndexVector>,
    current: AtomicUsize,
}

impl IIterator_Impl<IInspectable> for Iter_Impl {
    fn Current(&self) -> Result<IInspectable> {
        self.owner.GetAt(self.current.load(Ordering::Relaxed) as u32)
    }

    fn HasCurrent(&self) -> Result<bool> {
        Ok(self.current.load(Ordering::Relaxed) < self.owner.len())
    }

    fn MoveNext(&self) -> Result<bool> {
        let len = self.owner.len();
        let current = self.current.load(Ordering::Relaxed);
        if current < len {
            self.current.store(current + 1, Ordering::Relaxed);
        }
        Ok(current + 1 < len)
    }

    fn GetMany(&self, items: &mut [Option<IInspectable>]) -> Result<u32> {
        let start = self.current.load(Ordering::Relaxed);
        let read = self.owner.GetMany(start as u32, items)?;
        self.current.store(start + read as usize, Ordering::Relaxed);
        Ok(read)
    }
}

#[implement(IVectorChangedEventArgs)]
struct Changed {
    change: CollectionChange,
    index: u32,
}

impl IVectorChangedEventArgs_Impl for Changed_Impl {
    fn CollectionChange(&self) -> Result<CollectionChange> {
        Ok(self.change)
    }

    fn Index(&self) -> Result<u32> {
        Ok(self.index)
    }
}
