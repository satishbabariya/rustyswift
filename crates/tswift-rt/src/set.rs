//! Swift `Set` (`HashSet<T>`).
//!
//! Swift names that collide with inherent `HashSet` methods are renamed by the
//! compiler: `insert`/1 → `ts_insert`, `remove`/1 → `ts_remove`,
//! `union` → `ts_union`, `intersection` → `ts_intersection` (and, as
//! everywhere, `contains` → `ts_contains`, `count` → `ts_count`,
//! `filter` → `ts_filter`). Set-algebra arguments accept any sequence whose
//! elements are `T` or `&T` (`[T]`, `Set<T>`, `borrow s`, ranges).
//! Sequence algorithms (`map`, `sorted`, `forEach`, `min`, `reduce`, …) come
//! from [`SwiftSetSequence`]; iteration order is hash order, as in Swift.

use std::borrow::Borrow;
use std::collections::HashSet;
use std::hash::Hash;

use crate::sequence::seq_core;

/// Swift `Set` API on `HashSet<T>`.
pub trait SwiftSet {
    /// Swift `Element`.
    type Element;
    /// Swift `count` (renamed).
    fn ts_count(&self) -> i64;
    /// Swift `isEmpty`.
    fn isEmpty(&self) -> bool;
    /// Swift `contains(_:)` (renamed). Accepts `T` or `&T`.
    fn ts_contains<Q: Borrow<Self::Element>>(&self, x: Q) -> bool;
    /// Swift `insert(_:)` (renamed: collides with `HashSet::insert`):
    /// `(inserted, memberAfterInsert)`.
    fn ts_insert(&mut self, x: Self::Element) -> (bool, Self::Element);
    /// Swift `update(with:)`: inserts or replaces, returning the replaced member.
    fn update__with(&mut self, x: Self::Element) -> Option<Self::Element>;
    /// Swift `remove(_:)` (renamed: collides with `HashSet::remove`): the removed member.
    fn ts_remove<Q: Borrow<Self::Element>>(&mut self, x: Q) -> Option<Self::Element>;
    /// Swift `removeAll()`.
    fn removeAll(&mut self);
    /// Swift `removeFirst()`: removes some member (traps when empty).
    fn removeFirst(&mut self) -> Self::Element;
    /// Swift `popFirst()`.
    fn popFirst(&mut self) -> Option<Self::Element>;
    /// Swift `union(_:)` (renamed: collides with `HashSet::union`).
    fn ts_union<S: IntoIterator>(&self, other: S) -> HashSet<Self::Element>
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `intersection(_:)` (renamed: collides with `HashSet::intersection`).
    fn ts_intersection<S: IntoIterator>(&self, other: S) -> HashSet<Self::Element>
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `subtracting(_:)`.
    fn subtracting<S: IntoIterator>(&self, other: S) -> HashSet<Self::Element>
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `symmetricDifference(_:)`.
    fn symmetricDifference<S: IntoIterator>(&self, other: S) -> HashSet<Self::Element>
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `formUnion(_:)`.
    fn formUnion<S: IntoIterator>(&mut self, other: S)
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `formIntersection(_:)`.
    fn formIntersection<S: IntoIterator>(&mut self, other: S)
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `subtract(_:)`.
    fn subtract<S: IntoIterator>(&mut self, other: S)
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `formSymmetricDifference(_:)`.
    fn formSymmetricDifference<S: IntoIterator>(&mut self, other: S)
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `isSubset(of:)`.
    fn isSubset__of<S: IntoIterator>(&self, other: S) -> bool
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `isStrictSubset(of:)`.
    fn isStrictSubset__of<S: IntoIterator>(&self, other: S) -> bool
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `isSuperset(of:)`.
    fn isSuperset__of<S: IntoIterator>(&self, other: S) -> bool
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `isStrictSuperset(of:)`.
    fn isStrictSuperset__of<S: IntoIterator>(&self, other: S) -> bool
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `isDisjoint(with:)`.
    fn isDisjoint__with<S: IntoIterator>(&self, other: S) -> bool
    where
        S::Item: Borrow<Self::Element>;
    /// Swift `filter(_:)` on a Set, which returns a Set (renamed).
    fn ts_filter<F: FnMut(Self::Element) -> bool>(&self, f: F) -> HashSet<Self::Element>;
}

fn collect_set<T: Eq + Hash + Clone, S: IntoIterator>(other: S) -> HashSet<T>
where
    S::Item: Borrow<T>,
{
    other.into_iter().map(|e| e.borrow().clone()).collect()
}

impl<T: Eq + Hash + Clone> SwiftSet for HashSet<T> {
    type Element = T;
    fn ts_count(&self) -> i64 {
        self.len() as i64
    }
    fn isEmpty(&self) -> bool {
        self.is_empty()
    }
    fn ts_contains<Q: Borrow<T>>(&self, x: Q) -> bool {
        self.contains(x.borrow())
    }
    fn ts_insert(&mut self, x: T) -> (bool, T) {
        match self.get(&x) {
            Some(old) => (false, old.clone()),
            None => {
                self.insert(x.clone());
                (true, x)
            }
        }
    }
    fn update__with(&mut self, x: T) -> Option<T> {
        self.replace(x)
    }
    fn ts_remove<Q: Borrow<T>>(&mut self, x: Q) -> Option<T> {
        self.take(x.borrow())
    }
    fn removeAll(&mut self) {
        self.clear()
    }
    #[track_caller]
    fn removeFirst(&mut self) -> T {
        self.popFirst().unwrap_or_else(|| panic!("Fatal error: Can't removeFirst from an empty Set"))
    }
    fn popFirst(&mut self) -> Option<T> {
        let first = self.iter().next()?.clone();
        self.take(&first)
    }
    fn ts_union<S: IntoIterator>(&self, other: S) -> HashSet<T>
    where
        S::Item: Borrow<T>,
    {
        let mut out = self.clone();
        out.formUnion(other);
        out
    }
    fn ts_intersection<S: IntoIterator>(&self, other: S) -> HashSet<T>
    where
        S::Item: Borrow<T>,
    {
        let other: HashSet<T> = collect_set(other);
        self.iter().filter(|e| other.contains(*e)).cloned().collect()
    }
    fn subtracting<S: IntoIterator>(&self, other: S) -> HashSet<T>
    where
        S::Item: Borrow<T>,
    {
        let mut out = self.clone();
        out.subtract(other);
        out
    }
    fn symmetricDifference<S: IntoIterator>(&self, other: S) -> HashSet<T>
    where
        S::Item: Borrow<T>,
    {
        let mut out = self.clone();
        out.formSymmetricDifference(other);
        out
    }
    fn formUnion<S: IntoIterator>(&mut self, other: S)
    where
        S::Item: Borrow<T>,
    {
        for e in other {
            let e = e.borrow();
            if !self.contains(e) {
                self.insert(e.clone());
            }
        }
    }
    fn formIntersection<S: IntoIterator>(&mut self, other: S)
    where
        S::Item: Borrow<T>,
    {
        let other: HashSet<T> = collect_set(other);
        self.retain(|e| other.contains(e));
    }
    fn subtract<S: IntoIterator>(&mut self, other: S)
    where
        S::Item: Borrow<T>,
    {
        for e in other {
            self.remove(e.borrow());
        }
    }
    fn formSymmetricDifference<S: IntoIterator>(&mut self, other: S)
    where
        S::Item: Borrow<T>,
    {
        let other: HashSet<T> = collect_set(other);
        for e in other {
            if !self.remove(&e) {
                self.insert(e);
            }
        }
    }
    fn isSubset__of<S: IntoIterator>(&self, other: S) -> bool
    where
        S::Item: Borrow<T>,
    {
        self.is_subset(&collect_set(other))
    }
    fn isStrictSubset__of<S: IntoIterator>(&self, other: S) -> bool
    where
        S::Item: Borrow<T>,
    {
        let other: HashSet<T> = collect_set(other);
        self.len() < other.len() && self.is_subset(&other)
    }
    fn isSuperset__of<S: IntoIterator>(&self, other: S) -> bool
    where
        S::Item: Borrow<T>,
    {
        other.into_iter().all(|e| self.contains(e.borrow()))
    }
    fn isStrictSuperset__of<S: IntoIterator>(&self, other: S) -> bool
    where
        S::Item: Borrow<T>,
    {
        let other: HashSet<T> = collect_set(other);
        self.len() > other.len() && self.is_superset(&other)
    }
    fn isDisjoint__with<S: IntoIterator>(&self, other: S) -> bool
    where
        S::Item: Borrow<T>,
    {
        other.into_iter().all(|e| !self.contains(e.borrow()))
    }
    fn ts_filter<F: FnMut(T) -> bool>(&self, mut f: F) -> HashSet<T> {
        self.iter().filter(|e| f((*e).clone())).cloned().collect()
    }
}

/// Swift `Sequence` algorithms over a Set's elements (cloned, hash order):
/// `ts_map`, `forEach`, `sorted`, `sorted(by:)`, `min`/`max`, `reduce`,
/// `contains(where:)`, `allSatisfy`, `first`, …
pub trait SwiftSetSequence {
    /// Swift `Element`.
    type Element;
    /// Cloned elements, in hash order.
    fn ts_elems(&self) -> impl Iterator<Item = Self::Element> + '_;
    seq_core!();
}

impl<T: Clone> SwiftSetSequence for HashSet<T> {
    type Element = T;
    fn ts_elems(&self) -> impl Iterator<Item = T> + '_ {
        self.iter().cloned()
    }
}
