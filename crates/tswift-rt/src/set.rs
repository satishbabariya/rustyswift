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

// ───────────────────────────────────────────── OptionSet

/// Swift `OptionSet`: a struct with a `rawValue` bit mask and `static let` options. The compiler
/// implements [`SwiftOptionSet::ts_raw`] / [`SwiftOptionSet::ts_from_raw`] for a struct that
/// conforms to `OptionSet`; the set algebra comes from here. Names follow the compiler's renames
/// (`contains` → `ts_contains`, `union` → `ts_union`, `remove` → `ts_remove`, …).
pub trait SwiftOptionSet: Copy {
    /// The type of `rawValue` (an integer).
    type RawValue: Copy
        + PartialEq
        + Default
        + std::ops::BitAnd<Output = Self::RawValue>
        + std::ops::BitOr<Output = Self::RawValue>
        + std::ops::BitXor<Output = Self::RawValue>
        + std::ops::Not<Output = Self::RawValue>;
    /// The `rawValue` property.
    fn ts_raw(&self) -> Self::RawValue;
    /// `init(rawValue:)`.
    fn ts_from_raw(raw: Self::RawValue) -> Self;

    /// An array literal of options (`[.read, .write]`): their union.
    fn ts_from_elems<I: IntoIterator<Item = Self>>(elems: I) -> Self {
        Self::ts_from_raw(elems.into_iter().fold(Self::RawValue::default(), |a, e| a | e.ts_raw()))
    }
    /// Swift `isEmpty`.
    fn isEmpty(&self) -> bool {
        self.ts_raw() == Self::RawValue::default()
    }
    /// Swift `contains(_:)`: every bit of `m` is set.
    fn ts_contains(&self, m: Self) -> bool {
        self.ts_raw() & m.ts_raw() == m.ts_raw()
    }
    /// Swift `union(_:)`.
    fn ts_union(&self, o: Self) -> Self {
        Self::ts_from_raw(self.ts_raw() | o.ts_raw())
    }
    /// Swift `intersection(_:)`.
    fn ts_intersection(&self, o: Self) -> Self {
        Self::ts_from_raw(self.ts_raw() & o.ts_raw())
    }
    /// Swift `symmetricDifference(_:)`.
    fn symmetricDifference(&self, o: Self) -> Self {
        Self::ts_from_raw(self.ts_raw() ^ o.ts_raw())
    }
    /// Swift `subtracting(_:)`.
    fn subtracting(&self, o: Self) -> Self {
        Self::ts_from_raw(self.ts_raw() & !o.ts_raw())
    }
    /// Swift `isSubset(of:)`.
    fn isSubset__of(&self, o: Self) -> bool {
        o.ts_contains(*self)
    }
    /// Swift `isSuperset(of:)`.
    fn isSuperset__of(&self, o: Self) -> bool {
        self.ts_contains(o)
    }
    /// Swift `isDisjoint(with:)`.
    fn isDisjoint__with(&self, o: Self) -> bool {
        self.ts_raw() & o.ts_raw() == Self::RawValue::default()
    }
    /// Swift `insert(_:)`: `(inserted, memberAfterInsert)`.
    fn insert(&mut self, m: Self) -> (bool, Self) {
        let had = self.ts_contains(m);
        *self = self.ts_union(m);
        (!had, m)
    }
    /// Swift `remove(_:)`: the removed options, or `nil` if none of them were set.
    fn ts_remove(&mut self, m: Self) -> Option<Self> {
        let common = self.ts_intersection(m);
        *self = self.subtracting(m);
        if common.isEmpty() { None } else { Some(common) }
    }
    /// Swift `update(with:)`: the options of `m` already present, or `nil`.
    fn update__with(&mut self, m: Self) -> Option<Self> {
        let common = self.ts_intersection(m);
        *self = self.ts_union(m);
        if common.isEmpty() { None } else { Some(common) }
    }
    /// Swift `formUnion(_:)`.
    fn formUnion(&mut self, o: Self) {
        *self = self.ts_union(o);
    }
    /// Swift `formIntersection(_:)`.
    fn formIntersection(&mut self, o: Self) {
        *self = self.ts_intersection(o);
    }
    /// Swift `formSymmetricDifference(_:)`.
    fn formSymmetricDifference(&mut self, o: Self) {
        *self = self.symmetricDifference(o);
    }
    /// Swift `subtract(_:)`.
    fn subtract(&mut self, o: Self) {
        *self = self.subtracting(o);
    }
}
