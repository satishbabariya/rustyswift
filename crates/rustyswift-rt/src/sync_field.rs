//! [`SyncField`]: a `var` stored property of an actor in threaded mode (`--threads N`;
//! docs/design/proposals/multithreaded-concurrency.md §3, stage 4), and of an `@unchecked
//! Sendable` class or a `nonisolated(unsafe) var` of a `Sendable` class in either mode (stage 6).
//!
//! It is [`crate::Field`] over a `RwLock` instead of a `RefCell`, with the same accessors and the
//! same traps, so the class lowering of property accesses applies to it unchanged. Its lock is
//! only ever *tried*: the actor's queue lets one job at a time touch the actor's state, so the
//! lock is free whenever it is asked for, and an access it finds held is an overlapping access
//! within one job (Swift's exclusivity trap), or, from code that bypassed the queue, a data race,
//! which traps the same way rather than racing. A `SyncField<T>` is `Send + Sync` when `T` is
//! `Send + Sync`, so an actor whose state is Sendable can be shared between threads.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard, TryLockError};

/// A `var` stored property of an actor in threaded mode. See the module documentation.
pub struct SyncField<T> {
    cell: RwLock<T>,
}

impl<T> SyncField<T> {
    /// A property initialized to `value` (in `alloc_sendable`).
    pub const fn new(value: T) -> Self {
        SyncField { cell: RwLock::new(value) }
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    fn conflict(&self, at: &'static str, modification: bool) -> ! {
        // a failed read means a modification is in progress; a failed write, a read or one
        let previous = if modification && !matches!(self.cell.try_read(), Err(TryLockError::WouldBlock)) { "a read" } else { "a modification" };
        let current = if modification { "a modification" } else { "a read" };
        panic!(
            "Simultaneous accesses to {at}, but modification requires exclusive access. \
             Previous access ({previous}), current access ({current}). Fatal access conflict detected."
        )
    }

    #[track_caller]
    #[inline]
    fn shared(&self, at: &'static str) -> RwLockReadGuard<'_, T> {
        match self.cell.try_read() {
            Ok(r) => r,
            // a trap while the lock was held ends the process; this is never reached in practice
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            Err(TryLockError::WouldBlock) => self.conflict(at, false),
        }
    }

    #[track_caller]
    #[inline]
    fn exclusive(&self, at: &'static str) -> RwLockWriteGuard<'_, T> {
        match self.cell.try_write() {
            Ok(r) => r,
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            Err(TryLockError::WouldBlock) => self.conflict(at, true),
        }
    }

    /// An instantaneous read: a copy of the value.
    #[track_caller]
    #[inline]
    pub fn get(&self, at: &'static str) -> T
    where
        T: Clone,
    {
        self.shared(at).clone()
    }

    /// An instantaneous assignment; the old value is dropped after the access ends.
    #[track_caller]
    #[inline]
    pub fn set(&self, at: &'static str, value: T) {
        drop(self.replace(at, value));
    }

    /// Assigns and returns the old value.
    #[track_caller]
    #[inline]
    pub fn replace(&self, at: &'static str, value: T) -> T {
        let mut slot = self.exclusive(at);
        std::mem::replace(&mut *slot, value)
    }

    /// Takes the value, leaving `Default::default()`.
    #[track_caller]
    #[inline]
    pub fn take(&self, at: &'static str) -> T
    where
        T: Default,
    {
        self.replace(at, T::default())
    }

    /// A read access that lasts for `f` (a projection that runs no user code).
    #[track_caller]
    #[inline]
    pub fn read<R>(&self, at: &'static str, f: impl FnOnce(&T) -> R) -> R {
        f(&self.shared(at))
    }

    /// A modify access that lasts for `f`.
    #[track_caller]
    #[inline]
    pub fn modify<R>(&self, at: &'static str, f: impl FnOnce(&mut T) -> R) -> R {
        f(&mut self.exclusive(at))
    }

    /// Unchecked access when the object is uniquely borrowed (`deinit` bodies may use it).
    pub fn get_mut(&mut self) -> &mut T {
        self.cell.get_mut().unwrap_or_else(|e| e.into_inner())
    }

    /// Consumes the property.
    pub fn into_inner(self) -> T {
        self.cell.into_inner().unwrap_or_else(|e| e.into_inner())
    }
}

impl<T: Default> Default for SyncField<T> {
    fn default() -> Self {
        SyncField::new(T::default())
    }
}

impl<T: fmt::Debug> fmt::Debug for SyncField<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.cell.try_read() {
            Ok(v) => v.fmt(f),
            Err(_) => f.write_str("<being modified>"),
        }
    }
}

impl<T: PartialEq> PartialEq for SyncField<T> {
    #[track_caller]
    fn eq(&self, other: &Self) -> bool {
        *self.shared("<property>") == *other.shared("<property>")
    }
}
impl<T: Eq> Eq for SyncField<T> {}
impl<T: PartialOrd> PartialOrd for SyncField<T> {
    #[track_caller]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.shared("<property>").partial_cmp(&*other.shared("<property>"))
    }
}
impl<T: Hash> Hash for SyncField<T> {
    #[track_caller]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.shared("<property>").hash(state)
    }
}

#[cfg(test)]
mod tests {
    use super::SyncField;

    #[test]
    fn accessors() {
        let f = SyncField::new(vec![1i64]);
        f.modify("A.v", |v| v.push(2));
        assert_eq!(f.read("A.v", |v| v.len()), 2);
        // nested reads are fine, as with `Field`
        assert_eq!(f.read("A.v", |v| v[0] + f.get("A.v")[1]), 3);
        assert_eq!(f.replace("A.v", vec![]), vec![1, 2]);
        assert!(f.take("A.v").is_empty());
    }

    #[test]
    #[should_panic(expected = "Simultaneous accesses to A.v")]
    fn overlapping_modification_traps() {
        let f = SyncField::new(0i64);
        f.modify("A.v", |_| f.get("A.v"));
    }

    #[test]
    fn is_send_and_sync() {
        fn check<T: Send + Sync>() {}
        check::<SyncField<Vec<String>>>();
    }
}
