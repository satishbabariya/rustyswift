//! Swift `Set` (`HashSet<T>`).

use std::borrow::Borrow;
use std::collections::HashSet;
use std::hash::Hash;

use crate::describe::SwiftDescription;
use crate::sequence::seq_core;

/// Swift `Set` API on `HashSet<T>`. `insert` is the inherent `HashSet::insert`
/// (Swift's result is discardable); `remove` is renamed `ts_remove` because the
/// inherent one takes `&T`.
pub trait SwiftSet {
    /// Swift `Element`.
    type Elem;
    /// Swift `count` (renamed).
    fn ts_count(&self) -> i64;
    /// Swift `isEmpty`.
    fn isEmpty(&self) -> bool;
    /// Swift `contains(_:)` (renamed). Accepts `T` or `&T`.
    fn ts_contains<Q: Borrow<Self::Elem>>(&self, x: Q) -> bool;
    /// Swift `remove(_:)`: the removed member, if it was present.
    fn ts_remove<Q: Borrow<Self::Elem>>(&mut self, x: Q) -> Option<Self::Elem>;
    /// Swift `union(_:)`.
    fn union<S: IntoIterator<Item = Self::Elem>>(&self, other: S) -> Self;
    /// Swift `intersection(_:)`.
    fn intersection<S: IntoIterator<Item = Self::Elem>>(&self, other: S) -> Self;
    /// Swift `subtracting(_:)`.
    fn subtracting<S: IntoIterator<Item = Self::Elem>>(&self, other: S) -> Self;
    /// Swift `symmetricDifference(_:)`.
    fn symmetricDifference<S: IntoIterator<Item = Self::Elem>>(&self, other: S) -> Self;
    /// Swift `formUnion(_:)`.
    fn formUnion<S: IntoIterator<Item = Self::Elem>>(&mut self, other: S);
    /// Swift `isSubset(of:)`.
    fn isSubset__of(&self, other: &Self) -> bool;
    /// Swift `isSuperset(of:)`.
    fn isSuperset__of(&self, other: &Self) -> bool;
    /// Swift `isDisjoint(with:)`.
    fn isDisjoint__with(&self, other: &Self) -> bool;
    /// Swift `removeAll()`.
    fn removeAll(&mut self);
}

impl<T: Eq + Hash + Clone> SwiftSet for HashSet<T> {
    type Elem = T;
    fn ts_count(&self) -> i64 {
        self.len() as i64
    }
    fn isEmpty(&self) -> bool {
        self.is_empty()
    }
    fn ts_contains<Q: Borrow<T>>(&self, x: Q) -> bool {
        self.contains(x.borrow())
    }
    fn ts_remove<Q: Borrow<T>>(&mut self, x: Q) -> Option<T> {
        self.take(x.borrow())
    }
    fn union<S: IntoIterator<Item = T>>(&self, other: S) -> Self {
        let mut s = self.clone();
        s.extend(other);
        s
    }
    fn intersection<S: IntoIterator<Item = T>>(&self, other: S) -> Self {
        other.into_iter().filter(|e| self.contains(e)).collect()
    }
    fn subtracting<S: IntoIterator<Item = T>>(&self, other: S) -> Self {
        let o: HashSet<T> = other.into_iter().collect();
        self.iter().filter(|e| !o.contains(*e)).cloned().collect()
    }
    fn symmetricDifference<S: IntoIterator<Item = T>>(&self, other: S) -> Self {
        let o: HashSet<T> = other.into_iter().collect();
        self.symmetric_difference(&o).cloned().collect()
    }
    fn formUnion<S: IntoIterator<Item = T>>(&mut self, other: S) {
        self.extend(other);
    }
    fn isSubset__of(&self, other: &Self) -> bool {
        self.is_subset(other)
    }
    fn isSuperset__of(&self, other: &Self) -> bool {
        self.is_superset(other)
    }
    fn isDisjoint__with(&self, other: &Self) -> bool {
        self.is_disjoint(other)
    }
    fn removeAll(&mut self) {
        self.clear();
    }
}

/// Swift `Sequence` algorithms over a Set's members (cloned, in hash order).
pub trait SwiftSetSequence {
    /// Swift `Element`.
    type Element;
    /// Cloned members.
    fn ts_elems(&self) -> impl Iterator<Item = Self::Element> + '_;
    seq_core!();
}

impl<T: Clone> SwiftSetSequence for HashSet<T> {
    type Element = T;
    fn ts_elems(&self) -> impl Iterator<Item = T> + '_ {
        self.iter().cloned()
    }
}

impl<T: SwiftDescription> SwiftDescription for HashSet<T> {
    fn description(&self) -> String {
        let items: Vec<String> = self.iter().map(|e| e.debugDescription()).collect();
        format!("[{}]", items.join(", "))
    }
}
