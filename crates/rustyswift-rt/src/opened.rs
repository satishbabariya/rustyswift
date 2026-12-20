//! Opened existentials: the values a call opens, for the static requirements called on them.

use std::any::Any;

/// The opened existentials of this thread (`errors::TsLocals::opened`).
#[inline]
fn with_opened<R>(f: impl FnOnce(&mut Vec<Box<dyn Any>>) -> R) -> R {
    crate::errors::ts_locals(|l| {
        if l.opened.get().is_null() {
            l.opened.set(Box::into_raw(Box::new(Vec::new())));
        }
        // SAFETY: the pointer is this thread's own, allocated above and never freed; `f` cannot
        // reach it again (the closures passed here only push, truncate or search).
        f(unsafe { &mut *l.opened.get() })
    })
}

/// The guard of the existentials a call opens: a temporary of the call's statement, so they are
/// forgotten when the statement ends.
#[doc(hidden)]
pub struct TsOpen(std::cell::Cell<usize>);

impl TsOpen {
    #[inline]
    pub fn new() -> Self {
        TsOpen(std::cell::Cell::new(0))
    }
}

impl Default for TsOpen {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TsOpen {
    #[inline]
    fn drop(&mut self) {
        let n = self.0.get();
        if n > 0 {
            with_opened(|o| {
                let keep = o.len().saturating_sub(n);
                o.truncate(keep);
            });
        }
    }
}

/// `v`, an `any P` passed for a generic parameter, with `key(&v)` (what its static requirements
/// are called on) remembered until `g` is dropped.
#[inline]
pub fn ts_open_arg<V, K: 'static>(g: &TsOpen, v: V, key: impl FnOnce(&V) -> K) -> V {
    let k = key(&v);
    with_opened(|o| o.push(Box::new(k)));
    g.0.set(g.0.get() + 1);
    v
}

/// The latest opened existential's key of type `K` (`ts_open_arg`).
#[inline]
pub fn ts_opened<K: Clone + 'static>() -> K {
    with_opened(|o| o.iter().rev().find_map(|k| k.downcast_ref::<K>().cloned())).expect("rustyswift: a static requirement of an opened existential called outside the call that opened it")
}
