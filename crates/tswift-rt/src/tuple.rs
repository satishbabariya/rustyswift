//! Labeled-tuple element names for the pairs produced by Swift APIs:
//! Dictionary elements `(key:value:)` and `enumerated()` `(offset:element:)`.

/// `.key`/`.value`/`.offset`/`.element` on 2-tuples. These names come from
/// Swift's labeled tuples. The compiler lowers `$0.key` to `$0.key()`. Each
/// accessor returns a clone, so `$0.key == k && $0.value > 1` does not move
/// the tuple.
pub trait SwiftPair {
    /// First component.
    type A;
    /// Second component.
    type B;
    /// Dictionary element `.key`.
    fn key(&self) -> Self::A;
    /// Dictionary element `.value`.
    fn value(&self) -> Self::B;
    /// `enumerated()` element `.offset`.
    fn offset(&self) -> Self::A;
    /// `enumerated()` element `.element`.
    fn element(&self) -> Self::B;
}

impl<A: Clone, B: Clone> SwiftPair for (A, B) {
    type A = A;
    type B = B;
    fn key(&self) -> A {
        self.0.clone()
    }
    fn value(&self) -> B {
        self.1.clone()
    }
    fn offset(&self) -> A {
        self.0.clone()
    }
    fn element(&self) -> B {
        self.1.clone()
    }
}
