//! Swift `Hasher`, for a hand-written `func hash(into hasher: inout Hasher)`.
//!
//! A type that declares `hash(into:)` gets `impl std::hash::Hash` that runs it with a fresh
//! `Hasher` and writes the finished value into Rust's hasher, so `Set` and `Dictionary` use the
//! components the method combines (and only those).

use std::hash::{Hash, Hasher as _};

/// Swift `Hasher`.
#[derive(Default)]
pub struct Hasher {
    state: std::collections::hash_map::DefaultHasher,
}

impl Hasher {
    /// Swift `Hasher()` (the compiler calls a builtin type's no-argument initializer `new`).
    pub fn new() -> Self {
        Self::default()
    }
    /// Swift `combine(_:)`.
    pub fn combine<T: Hash>(&mut self, value: T) {
        value.hash(&mut self.state)
    }
    /// Swift `finalize()`, as an `Int`.
    pub fn finalize(self) -> i64 {
        self.state.finish() as i64
    }
    /// The compiler's `Hash` impl for a type with `hash(into:)`: runs `f` and feeds the result
    /// into `state`.
    pub fn ts_hash_with<H: std::hash::Hasher>(state: &mut H, f: impl FnOnce(&mut Hasher)) {
        let mut h = Hasher::default();
        f(&mut h);
        state.write_u64(h.state.finish());
    }
}
