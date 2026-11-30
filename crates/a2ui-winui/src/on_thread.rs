//! State of one UI thread that must be destroyed there.
//!
//! Hosts may release the library's objects on any thread: .NET releases them on its finalizer
//! thread. A renderer's state holds its surfaces' element trees, and a tree whose last references
//! go on another thread is not reliably destroyed (in the C# spike, host controls in a tree the
//! finalizer thread released stayed alive in some runs, through any number of collections; never
//! when the UI thread released it). Its `Drop`s also call XAML (stopping media, revoking element
//! handlers), which fails elsewhere. Released elsewhere, it is dropped on its thread's
//! `DispatcherQueue` instead (`drop_on`); only when the queue no longer runs work (the thread is
//! shutting down) is it leaked, never destroyed off its thread.

use std::mem::ManuallyDrop;
use std::sync::Mutex;
use std::thread::ThreadId;

use crate::backend::{DispatcherQueue, DispatcherQueueHandler};

/// Drops `value`, which belongs to `thread`: here when the caller is on it, otherwise on
/// `queue` (leaked if there is none, or it no longer runs work).
pub fn drop_on<T: 'static>(thread: ThreadId, queue: Option<&DispatcherQueue>, value: T) {
    if std::thread::current().id() == thread {
        return drop(value);
    }
    crate::tracker::trace(|| format!("{} handed to its thread", std::any::type_name::<T>()));
    let stray = Mutex::new(Some(Stray { thread, value: ManuallyDrop::new(value) }));
    if let Some(queue) = queue {
        // When the queue does not take the handler, or releases it unrun, the handler is
        // released here or there: `Stray` leaks its value then.
        let _ = queue.TryEnqueue(&DispatcherQueueHandler::new(move || {
            if let Ok(mut stray) = stray.lock() {
                drop(stray.take());
            }
            Ok(())
        }));
    }
}

/// A value on its way back to its thread. Dropped there, it drops the value; dropped anywhere
/// else, it leaks it.
struct Stray<T> {
    thread: ThreadId,
    value: ManuallyDrop<T>,
}

// SAFETY: the value is dropped only on `thread` (or never), and not used on the way.
unsafe impl<T> Send for Stray<T> {}

impl<T> Drop for Stray<T> {
    fn drop(&mut self) {
        let here = std::thread::current().id() == self.thread;
        crate::tracker::trace(|| format!("{} {}", std::any::type_name::<T>(), if here { "dropped on its thread" } else { "leaked" }));
        if here {
            // SAFETY: dropped once, here; the field is not used afterwards.
            unsafe { ManuallyDrop::drop(&mut self.value) }
        }
    }
}
