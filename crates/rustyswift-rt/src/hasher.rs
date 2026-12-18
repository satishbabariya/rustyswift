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

/// Hashing of a floating-point stored property in a synthesized `Hashable` conformance: Rust's
/// floats are not `Hash`, Swift's are. `0.0` and `-0.0` are equal, so they hash alike.
pub trait HashFloat {
    fn ts_hash_float<H: std::hash::Hasher>(&self, state: &mut H);
}

impl HashFloat for f64 {
    fn ts_hash_float<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_u64(if *self == 0.0 { 0 } else { self.to_bits() });
    }
}

impl HashFloat for f32 {
    fn ts_hash_float<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_u32(if *self == 0.0 { 0 } else { self.to_bits() });
    }
}

impl<T: HashFloat> HashFloat for Option<T> {
    fn ts_hash_float<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            Some(v) => {
                state.write_u8(1);
                v.ts_hash_float(state);
            }
            None => state.write_u8(0),
        }
    }
}

/// Hashing of a `Set` or `Dictionary` stored property in a synthesized `Hashable` conformance:
/// Rust's `HashSet` and `HashMap` are not `Hash`, Swift's `Set` and `Dictionary` are. Equal
/// collections iterate in different orders, so each element is hashed on its own and the
/// hashes are combined in an order-independent way (a sum).
pub trait HashUnordered {
    fn ts_hash_unordered<H: std::hash::Hasher>(&self, state: &mut H);
}

fn element_hash<T: std::hash::Hash + ?Sized>(x: &T) -> u64 {
    use std::hash::Hasher as _;
    let mut h = std::hash::DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

impl<T: std::hash::Hash, S> HashUnordered for std::collections::HashSet<T, S> {
    fn ts_hash_unordered<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_usize(self.len());
        state.write_u64(self.iter().fold(0u64, |acc, x| acc.wrapping_add(element_hash(x))));
    }
}

impl<K: std::hash::Hash, V: std::hash::Hash, S> HashUnordered for std::collections::HashMap<K, V, S> {
    fn ts_hash_unordered<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_usize(self.len());
        state.write_u64(self.iter().fold(0u64, |acc, kv| acc.wrapping_add(element_hash(&kv))));
    }
}

/// A `Set` hashed independently of its order, each element by `f` (generated for the element's
/// Swift type, which may hold more sets).
pub fn ts_hash_set_by<T, S, H: std::hash::Hasher>(s: &std::collections::HashSet<T, S>, state: &mut H, f: impl Fn(&T, &mut std::hash::DefaultHasher)) {
    use std::hash::Hasher as _;
    state.write_usize(s.len());
    state.write_u64(s.iter().fold(0u64, |acc, x| {
        let mut h = std::hash::DefaultHasher::new();
        f(x, &mut h);
        acc.wrapping_add(h.finish())
    }));
}

/// A `Dictionary` hashed independently of its order, each entry by `f`.
pub fn ts_hash_map_by<K, V, S, H: std::hash::Hasher>(m: &std::collections::HashMap<K, V, S>, state: &mut H, f: impl Fn(&K, &V, &mut std::hash::DefaultHasher)) {
    use std::hash::Hasher as _;
    state.write_usize(m.len());
    state.write_u64(m.iter().fold(0u64, |acc, (k, v)| {
        let mut h = std::hash::DefaultHasher::new();
        f(k, v, &mut h);
        acc.wrapping_add(h.finish())
    }));
}

impl<T: HashUnordered> HashUnordered for Option<T> {
    fn ts_hash_unordered<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            Some(v) => {
                state.write_u8(1);
                v.ts_hash_unordered(state);
            }
            None => state.write_u8(0),
        }
    }
}

#[cfg(test)]
mod unordered_tests {
    use super::HashUnordered;
    use std::hash::Hasher as _;

    fn h<T: HashUnordered>(x: &T) -> u64 {
        let mut s = std::hash::DefaultHasher::new();
        x.ts_hash_unordered(&mut s);
        s.finish()
    }

    #[test]
    fn equal_sets_hash_alike() {
        let a: std::collections::HashSet<String> = (0..50).map(|i| i.to_string()).collect();
        let b: std::collections::HashSet<String> = (0..50).rev().map(|i| i.to_string()).collect();
        assert_eq!(h(&a), h(&b));
        let c: std::collections::HashSet<String> = (1..51).map(|i| i.to_string()).collect();
        assert_ne!(h(&a), h(&c));
    }
}

/// Swift `hashValue` on any `Hashable` value: the value hashed by a fresh `Hasher`.
#[allow(non_snake_case)]
pub trait SwiftHashValue {
    /// Swift `x.hashValue`.
    fn hashValue(&self) -> i64;
}

impl<T: Hash + ?Sized> SwiftHashValue for T {
    fn hashValue(&self) -> i64 {
        let mut h = Hasher::new();
        h.combine(self);
        h.finalize()
    }
}
