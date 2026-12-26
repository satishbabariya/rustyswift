//! Swift's collection protocols as generic constraints: [`Collection`],
//! [`BidirectionalCollection`], [`RandomAccessCollection`], [`MutableCollection`] and
//! [`RangeReplaceableCollection`] (#330).
//!
//! `func f<C: Collection>(_ c: C)` is `fn f<C: ::rustyswift_rt::Collection>(c: C)`, and
//! `extension Collection { … }` is an extension trait implemented for every `C: Collection`.
//! Each collection has its own `Index`:
//!
//! | Swift | Rust | `Index` |
//! |---|---|---|
//! | `[T]`, `ArraySlice<T>` | `Vec<T>`, `ArraySlice<T>` | `Int` (a slice keeps its base's indices) |
//! | `String`, `Substring` | `String` | `Int`, a Character offset (`String.Index`) |
//! | `[K: V]`, `Set<T>` | `HashMap`, `HashSet` | `Int`, a position in iteration order |
//! | `Range<Int>` | `Range<i64>` (every integer type) | the element |
//! | `ClosedRange<Int>` | `RangeInclusive<i64>` (every integer type) | `i128`, so `endIndex` can pass `MAX` |
//! | a user type that declares `Collection` | the type | its `startIndex`'s type |
//!
//! These traits are not in the prelude: their methods are found through a generic parameter's
//! bounds (and inside `extension Collection`), so calls on concrete types keep using the
//! cheaper extension traits of each type (`SwiftCollection`, `SwiftString`, …). A user
//! collection's calls name the trait: `::rustyswift_rt::Collection::ts_count(&ring)`.
//!
//! Elements are returned by value (a clone), as everywhere in the runtime.

use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::character::Character;
use crate::slice::ArraySlice;

/// Swift `Collection`: a sequence whose elements can be visited more than once, by index.
///
/// An implementation provides `startIndex`, `endIndex`, `index(after:)` and the subscript
/// ([`ts_subscript`](Collection::ts_subscript)); everything else has a default, and the std
/// collections override the ones they do faster.
pub trait Collection {
    /// Swift `Element`. (A collection is not required to be a Rust `IntoIterator`: a `String`
    /// is not one. Generic code iterates it with [`ts_elems`](Collection::ts_elems).)
    type Element: Clone + 'static;
    /// Swift `Index`: a plain value (`Copy`), so generic code can use one index many times
    /// without copying it explicitly.
    type Index: Copy + PartialOrd + 'static;

    /// Swift `startIndex`.
    fn startIndex(&self) -> Self::Index;
    /// Swift `endIndex` (one past the last element).
    fn endIndex(&self) -> Self::Index;
    /// Swift `index(after:)`.
    fn index__after(&self, i: Self::Index) -> Self::Index;
    /// Swift `subscript(position:)`: a copy of the element at `i` (traps when out of range).
    fn ts_subscript(&self, i: Self::Index) -> Self::Element;

    /// The elements in order, by value.
    fn ts_elems(&self) -> impl Iterator<Item = Self::Element> + '_ {
        let end = self.endIndex();
        let mut i = self.startIndex();
        std::iter::from_fn(move || {
            if i >= end {
                return None;
            }
            let e = self.ts_subscript(i);
            i = self.index__after(i);
            Some(e)
        })
    }
    /// Swift `count`.
    fn ts_count(&self) -> i64 {
        self.distance__from_to(self.startIndex(), self.endIndex())
    }
    /// Swift `isEmpty`.
    fn isEmpty(&self) -> bool {
        self.startIndex() == self.endIndex()
    }
    /// Swift `first`.
    fn ts_first(&self) -> Option<Self::Element> {
        if self.isEmpty() { None } else { Some(self.ts_subscript(self.startIndex())) }
    }
    /// Swift `indices`.
    fn indices(&self) -> Vec<Self::Index> {
        let (mut i, end) = (self.startIndex(), self.endIndex());
        let mut out = Vec::new();
        while i < end {
            out.push(i);
            i = self.index__after(i);
        }
        out
    }
    /// Swift `formIndex(after:)`.
    fn formIndex__after(&self, i: &mut Self::Index) {
        *i = self.index__after(*i);
    }
    /// Swift `index(_:offsetBy:)`. A negative offset needs a `BidirectionalCollection`.
    #[track_caller]
    fn index___offsetBy(&self, i: Self::Index, n: i64) -> Self::Index {
        if n < 0 {
            return self.ts_index_back(i, -n);
        }
        let mut i = i;
        for _ in 0..n {
            i = self.index__after(i);
        }
        i
    }
    /// Swift `index(_:offsetBy:limitedBy:)`: `nil` when the walk would pass `limit`.
    fn index___offsetBy_limitedBy(&self, i: Self::Index, n: i64, limit: Self::Index) -> Option<Self::Index> {
        let mut i = i;
        if n >= 0 {
            for _ in 0..n {
                if i == limit {
                    return None;
                }
                i = self.index__after(i);
            }
            return Some(i);
        }
        for _ in 0..-n {
            if i == limit {
                return None;
            }
            i = self.ts_index_back(i, 1);
        }
        Some(i)
    }
    /// Swift `distance(from:to:)`.
    fn distance__from_to(&self, from: Self::Index, to: Self::Index) -> i64 {
        let (mut i, mut n) = (from, 0i64);
        if from <= to {
            while i < to {
                i = self.index__after(i);
                n += 1;
            }
            n
        } else {
            let (mut j, mut m) = (to, 0i64);
            while j < from {
                j = self.index__after(j);
                m += 1;
            }
            -m
        }
    }
    /// `n` steps back from `i`: `BidirectionalCollection`'s `index(before:)` for the default
    /// `index(_:offsetBy:)` with a negative offset; a forward-only collection traps, as Swift's does.
    #[track_caller]
    fn ts_index_back(&self, i: Self::Index, n: i64) -> Self::Index {
        let _ = (i, n);
        panic!("Fatal error: Only BidirectionalCollections can be advanced by a negative amount")
    }

    // ── Sequence algorithms, by element

    /// Swift `forEach(_:)`.
    fn forEach<F: FnMut(Self::Element)>(&self, f: F) {
        self.ts_elems().for_each(f)
    }
    /// Swift `map(_:)`.
    fn ts_map<U, F: FnMut(Self::Element) -> U>(&self, f: F) -> Vec<U> {
        self.ts_elems().map(f).collect()
    }
    /// Swift `compactMap(_:)`.
    fn compactMap<U, F: FnMut(Self::Element) -> Option<U>>(&self, f: F) -> Vec<U> {
        self.ts_elems().filter_map(f).collect()
    }
    /// Swift `flatMap(_:)`.
    fn flatMap<S: IntoIterator, F: FnMut(Self::Element) -> S>(&self, f: F) -> Vec<S::Item> {
        self.ts_elems().flat_map(f).collect()
    }
    /// Swift `filter(_:)`.
    fn ts_filter<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Vec<Self::Element> {
        self.ts_elems().filter(|e| f(e.clone())).collect()
    }
    /// Swift `reduce(_:_:)`.
    fn ts_reduce<U, F: FnMut(U, Self::Element) -> U>(&self, initial: U, f: F) -> U {
        self.ts_elems().fold(initial, f)
    }
    /// Swift `reduce(into:_:)`.
    fn reduce__into_<U, F: FnMut(&mut U, Self::Element)>(&self, initial: U, mut f: F) -> U {
        let mut acc = initial;
        for e in self.ts_elems() {
            f(&mut acc, e);
        }
        acc
    }
    /// Swift `enumerated()`.
    fn enumerated(&self) -> Vec<(i64, Self::Element)> {
        self.ts_elems().enumerate().map(|(i, e)| (i as i64, e)).collect()
    }
    /// Swift `contains(where:)`.
    fn contains__where<F: FnMut(Self::Element) -> bool>(&self, f: F) -> bool {
        self.ts_elems().any(f)
    }
    /// Swift `contains(_:)`.
    fn ts_contains<Q: Borrow<Self::Element>>(&self, x: Q) -> bool
    where
        Self::Element: PartialEq,
    {
        let x = x.borrow();
        self.ts_elems().any(|e| &e == x)
    }
    /// Swift `allSatisfy(_:)`.
    fn allSatisfy<F: FnMut(Self::Element) -> bool>(&self, f: F) -> bool {
        self.ts_elems().all(f)
    }
    /// Swift `first(where:)`.
    fn first__where<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Option<Self::Element> {
        self.ts_elems().find(|e| f(e.clone()))
    }
    /// Swift `count(where:)`.
    fn count__where<F: FnMut(Self::Element) -> bool>(&self, f: F) -> i64 {
        self.ts_elems().map(f).filter(|b| *b).count() as i64
    }
    /// Swift `firstIndex(where:)`: the collection's own index.
    fn firstIndex__where<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Option<Self::Index> {
        let (mut i, end) = (self.startIndex(), self.endIndex());
        while i < end {
            if f(self.ts_subscript(i)) {
                return Some(i);
            }
            i = self.index__after(i);
        }
        None
    }
    /// Swift `firstIndex(of:)`.
    fn firstIndex__of<Q: Borrow<Self::Element>>(&self, x: Q) -> Option<Self::Index>
    where
        Self::Element: PartialEq,
    {
        let x = x.borrow();
        self.firstIndex__where(|e| &e == x)
    }
    /// Swift `min()`.
    fn ts_min(&self) -> Option<Self::Element>
    where
        Self::Element: PartialOrd,
    {
        self.ts_elems().fold(None, |m, e| match m {
            Some(m) if e.partial_cmp(&m) != Some(std::cmp::Ordering::Less) => Some(m),
            _ => Some(e),
        })
    }
    /// Swift `max()`.
    fn ts_max(&self) -> Option<Self::Element>
    where
        Self::Element: PartialOrd,
    {
        self.ts_elems().fold(None, |m, e| match m {
            Some(m) if m.partial_cmp(&e) != Some(std::cmp::Ordering::Less) => Some(m),
            _ => Some(e),
        })
    }
    /// Swift `min(by:)`.
    fn min__by<F: FnMut(&Self::Element, &Self::Element) -> bool>(&self, mut f: F) -> Option<Self::Element> {
        self.ts_elems().fold(None, |m, e| match m {
            Some(m) if !f(&e, &m) => Some(m),
            _ => Some(e),
        })
    }
    /// Swift `max(by:)`.
    fn max__by<F: FnMut(&Self::Element, &Self::Element) -> bool>(&self, mut f: F) -> Option<Self::Element> {
        self.ts_elems().fold(None, |m, e| match m {
            Some(m) if !f(&m, &e) => Some(m),
            _ => Some(e),
        })
    }
    /// Swift `sorted()`.
    fn sorted(&self) -> Vec<Self::Element>
    where
        Self::Element: PartialOrd,
    {
        let mut v: Vec<_> = self.ts_elems().collect();
        v.sort_by(crate::sequence::partial);
        v
    }
    /// Swift `sorted(by:)`.
    fn sorted__by<F: FnMut(&Self::Element, &Self::Element) -> bool>(&self, mut f: F) -> Vec<Self::Element> {
        let mut v: Vec<_> = self.ts_elems().collect();
        v.sort_by(|a, b| crate::sequence::ordering_from(&mut f, a, b));
        v
    }
    /// Swift `reversed()`.
    fn reversed(&self) -> Vec<Self::Element> {
        let mut v: Vec<_> = self.ts_elems().collect();
        <[_]>::reverse(&mut v); // the slice method: `v.reverse()` finds the Swift-named one, this method's twin
        v
    }
    /// Swift `prefix(_:)`.
    #[track_caller]
    fn prefix(&self, n: i64) -> Vec<Self::Element> {
        self.ts_elems().take(crate::util::count(n, "take")).collect()
    }
    /// Swift `suffix(_:)`.
    #[track_caller]
    fn suffix(&self, n: i64) -> Vec<Self::Element> {
        let n = crate::util::count(n, "take");
        let mut v: Vec<_> = self.ts_elems().collect();
        v.drain(..v.len().saturating_sub(n));
        v
    }
    /// Swift `dropFirst()`.
    fn dropFirst(&self) -> Vec<Self::Element> {
        self.ts_elems().skip(1).collect()
    }
    /// Swift `dropFirst(_:)`.
    #[track_caller]
    fn ts_dropFirst_1(&self, n: i64) -> Vec<Self::Element> {
        self.ts_elems().skip(crate::util::count(n, "drop")).collect()
    }
    /// Swift `dropLast()`.
    fn dropLast(&self) -> Vec<Self::Element> {
        self.ts_dropLast_1(1)
    }
    /// Swift `dropLast(_:)`.
    #[track_caller]
    fn ts_dropLast_1(&self, n: i64) -> Vec<Self::Element> {
        let n = crate::util::count(n, "drop");
        let mut v: Vec<_> = self.ts_elems().collect();
        v.truncate(v.len().saturating_sub(n));
        v
    }
    /// Swift `prefix(while:)`.
    fn prefix__while<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Vec<Self::Element> {
        self.ts_elems().take_while(|e| f(e.clone())).collect()
    }
    /// Swift `drop(while:)`.
    fn drop__while<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Vec<Self::Element> {
        self.ts_elems().skip_while(|e| f(e.clone())).collect()
    }
    /// Swift `starts(with:)`.
    fn starts__with<S>(&self, prefix: S) -> bool
    where
        S: IntoIterator,
        S::Item: Borrow<Self::Element>,
        Self::Element: PartialEq,
    {
        let mut it = self.ts_elems();
        prefix.into_iter().all(|p| it.next().is_some_and(|e| &e == p.borrow()))
    }
    /// Swift `elementsEqual(_:)`.
    fn elementsEqual<S>(&self, other: S) -> bool
    where
        S: IntoIterator,
        S::Item: Borrow<Self::Element>,
        Self::Element: PartialEq,
    {
        let mut it = self.ts_elems();
        let mut ot = other.into_iter();
        loop {
            match (it.next(), ot.next()) {
                (None, None) => return true,
                (Some(a), Some(b)) if &a == b.borrow() => {}
                _ => return false,
            }
        }
    }
    /// Swift `makeIterator()`.
    fn makeIterator(&self) -> std::vec::IntoIter<Self::Element> {
        self.ts_elems().collect::<Vec<_>>().into_iter()
    }
}

/// Swift `BidirectionalCollection`: a collection that can also step back.
pub trait BidirectionalCollection: Collection {
    /// Swift `index(before:)`.
    fn index__before(&self, i: Self::Index) -> Self::Index;
    /// Swift `formIndex(before:)`.
    fn formIndex__before(&self, i: &mut Self::Index) {
        *i = self.index__before(*i);
    }
    /// Swift `last`.
    fn ts_last(&self) -> Option<Self::Element> {
        if self.isEmpty() { None } else { Some(self.ts_subscript(self.index__before(self.endIndex()))) }
    }
    /// Swift `lastIndex(where:)`.
    fn lastIndex__where<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Option<Self::Index> {
        let (start, mut i) = (self.startIndex(), self.endIndex());
        while i > start {
            i = self.index__before(i);
            if f(self.ts_subscript(i)) {
                return Some(i);
            }
        }
        None
    }
    /// Swift `lastIndex(of:)`.
    fn lastIndex__of<Q: Borrow<Self::Element>>(&self, x: Q) -> Option<Self::Index>
    where
        Self::Element: PartialEq,
    {
        let x = x.borrow();
        self.lastIndex__where(|e| &e == x)
    }
}

/// Swift `RandomAccessCollection`: a bidirectional collection whose index moves in constant time.
pub trait RandomAccessCollection: BidirectionalCollection {}

/// Swift `MutableCollection`: elements can be replaced in place.
pub trait MutableCollection: Collection {
    /// Swift `subscript(position:)`'s setter.
    fn ts_subscript_set(&mut self, i: Self::Index, value: Self::Element);
    /// Swift `swapAt(_:_:)`.
    fn swapAt(&mut self, i: Self::Index, j: Self::Index) {
        let (a, b) = (self.ts_subscript(i), self.ts_subscript(j));
        self.ts_subscript_set(i, b);
        self.ts_subscript_set(j, a);
    }
    /// The elements, in order, written back to the collection's positions.
    #[doc(hidden)]
    fn ts_write_back(&mut self, xs: Vec<Self::Element>) {
        let mut i = self.startIndex();
        for x in xs {
            self.ts_subscript_set(i, x);
            i = self.index__after(i);
        }
    }
    /// Swift `sort()`.
    fn ts_sort(&mut self)
    where
        Self::Element: PartialOrd,
    {
        let xs = self.sorted();
        self.ts_write_back(xs);
    }
    /// Swift `sort(by:)`.
    fn sort__by<F: FnMut(&Self::Element, &Self::Element) -> bool>(&mut self, f: F) {
        let xs = self.sorted__by(f);
        self.ts_write_back(xs);
    }
    /// Swift `reverse()` (a `BidirectionalCollection`'s).
    fn reverse(&mut self)
    where
        Self: BidirectionalCollection,
    {
        let xs = self.reversed();
        self.ts_write_back(xs);
    }
}

/// Swift `RangeReplaceableCollection`: an empty value and `replaceSubrange(_:with:)`; every
/// other member is built on those two, and the std collections override the ones they do faster.
pub trait RangeReplaceableCollection: Collection + Sized {
    /// Swift `init()`.
    fn ts_rrc_empty() -> Self;
    /// Swift `replaceSubrange(_:with:)`: the elements in `r` become `xs`.
    fn replaceSubrange___with(&mut self, r: std::ops::Range<Self::Index>, xs: Vec<Self::Element>);
    /// Swift `append(_:)`.
    fn ts_append(&mut self, x: Self::Element) {
        let e = self.endIndex();
        self.replaceSubrange___with(e..e, vec![x]);
    }
    /// Swift `insert(_:at:)`.
    fn insert___at(&mut self, x: Self::Element, i: Self::Index) {
        self.replaceSubrange___with(i..i, vec![x]);
    }
    /// Swift `insert(contentsOf:at:)`.
    fn insert__contentsOf_at<S: IntoIterator<Item = Self::Element>>(&mut self, xs: S, i: Self::Index) {
        self.replaceSubrange___with(i..i, xs.into_iter().collect());
    }
    /// Swift `remove(at:)`.
    #[track_caller]
    fn remove__at(&mut self, i: Self::Index) -> Self::Element {
        let x = self.ts_subscript(i);
        let next = self.index__after(i);
        self.replaceSubrange___with(i..next, Vec::new());
        x
    }
    /// Swift `removeSubrange(_:)`.
    fn removeSubrange(&mut self, r: std::ops::Range<Self::Index>) {
        self.replaceSubrange___with(r, Vec::new());
    }
    /// Swift `removeAll()`.
    fn removeAll(&mut self) {
        *self = Self::ts_rrc_empty();
    }
    /// Swift `removeAll(where:)`.
    fn removeAll__where(&mut self, mut f: impl FnMut(Self::Element) -> bool) {
        let keep: Vec<Self::Element> = self.ts_elems().filter(|x| !f(x.clone())).collect();
        let (s, e) = (self.startIndex(), self.endIndex());
        self.replaceSubrange___with(s..e, keep);
    }
    /// Swift `append(contentsOf:)`.
    fn append__contentsOf<S: IntoIterator<Item = Self::Element>>(&mut self, xs: S) {
        let e = self.endIndex();
        self.replaceSubrange___with(e..e, xs.into_iter().collect());
    }
    /// Swift `removeFirst()`.
    #[track_caller]
    fn removeFirst(&mut self) -> Self::Element {
        if self.isEmpty() {
            panic!("Fatal error: Can't remove first element from an empty collection");
        }
        self.remove__at(self.startIndex())
    }
    /// Swift `removeFirst(_:)`.
    #[track_caller]
    fn ts_removeFirst_1(&mut self, n: i64) {
        if n < 0 || n > self.ts_count() {
            panic!("Fatal error: Can't remove more items from a collection than it contains");
        }
        let s = self.startIndex();
        let e = self.index___offsetBy(s, n);
        self.replaceSubrange___with(s..e, Vec::new());
    }
    /// Swift `removeLast()` (of a `BidirectionalCollection`).
    #[track_caller]
    fn removeLast(&mut self) -> Self::Element
    where
        Self: BidirectionalCollection,
    {
        if self.isEmpty() {
            panic!("Fatal error: Can't remove last element from an empty collection");
        }
        self.remove__at(self.index__before(self.endIndex()))
    }
    /// Swift `popLast()` (of a `BidirectionalCollection`).
    fn popLast(&mut self) -> Option<Self::Element>
    where
        Self: BidirectionalCollection,
    {
        if self.isEmpty() { None } else { Some(self.removeLast()) }
    }
}

// ─────────────────────────────────────────── a walk over any collection

/// `Array(c)` for a generic `C: Collection`: its elements, in index order.
pub fn ts_collection_array<C: Collection + ?Sized>(c: &C) -> Vec<C::Element> {
    c.ts_elems().collect()
}

/// Swift `IndexingIterator`: iterates a collection it owns by its indices (`for x in c` on a
/// user collection).
pub struct IndexingIterator<C: Collection> {
    c: C,
    i: C::Index,
    end: C::Index,
}

impl<C: Collection> IndexingIterator<C> {
    /// An iterator over all of `c`.
    pub fn new(c: C) -> Self {
        let (i, end) = (c.startIndex(), c.endIndex());
        IndexingIterator { c, i, end }
    }
}

impl<C: Collection> Iterator for IndexingIterator<C> {
    type Item = C::Element;
    fn next(&mut self) -> Option<C::Element> {
        if self.i >= self.end {
            return None;
        }
        let e = self.c.ts_subscript(self.i);
        self.i = self.c.index__after(self.i);
        Some(e)
    }
}

/// Swift `Slice<Base>`: what a range subscript of a program's own collection gives
/// (`ring[a..<b]`) and a collection extension's `SubSequence`. It keeps the base's indices, as in
/// Swift, so `slice.startIndex` is the position the range started at. The elements are copied
/// when the slice is made (a Swift slice is a value too: changing the base later does not change it).
pub struct Slice<C: Collection + ?Sized> {
    idx: Vec<C::Index>,
    elems: Vec<C::Element>,
    end: C::Index,
}

impl<C: Collection + ?Sized> Clone for Slice<C> {
    fn clone(&self) -> Self {
        Slice { idx: self.idx.clone(), elems: self.elems.clone(), end: self.end }
    }
}

impl<C: Collection + ?Sized> Slice<C> {
    /// The positions `start..<end` of `c`.
    #[track_caller]
    pub fn new(c: &C, start: C::Index, end: C::Index) -> Self {
        if start < c.startIndex() || end > c.endIndex() || end < start {
            panic!("Fatal error: Range out of bounds");
        }
        let (mut idx, mut elems, mut i) = (vec![], vec![], start);
        while i < end {
            idx.push(i);
            elems.push(c.ts_subscript(i));
            i = c.index__after(i);
        }
        Slice { idx, elems, end }
    }
    /// `slice[r]`: the slice's positions in `r`, a slice of the same base (as in Swift, where a
    /// `Slice`'s `SubSequence` is itself).
    #[track_caller]
    pub fn ts_sub<R: SliceBounds<C::Index>>(&self, r: R) -> Self {
        let (start, end) = r.ts_slice_bounds(self);
        let (a, b) = (self.pos(start), self.pos(end));
        if b < a {
            panic!("Fatal error: Range out of bounds");
        }
        Slice { idx: self.idx[a..b].to_vec(), elems: self.elems[a..b].to_vec(), end }
    }
    #[track_caller]
    fn pos(&self, i: C::Index) -> usize {
        match self.idx.binary_search_by(|x| x.partial_cmp(&i).unwrap_or(std::cmp::Ordering::Less)) {
            Ok(p) => p,
            Err(p) if i == self.end => p,
            Err(_) => panic!("Fatal error: Index out of bounds"),
        }
    }
}

impl<C: Collection + ?Sized> Collection for Slice<C> {
    type Element = C::Element;
    type Index = C::Index;
    fn startIndex(&self) -> C::Index {
        self.idx.first().copied().unwrap_or(self.end)
    }
    fn endIndex(&self) -> C::Index {
        self.end
    }
    #[track_caller]
    fn index__after(&self, i: C::Index) -> C::Index {
        let p = self.pos(i) + 1;
        if p > self.idx.len() {
            panic!("Fatal error: Can't advance past endIndex");
        }
        self.idx.get(p).copied().unwrap_or(self.end)
    }
    #[track_caller]
    fn ts_subscript(&self, i: C::Index) -> C::Element {
        match self.elems.get(self.pos(i)) {
            Some(e) => e.clone(),
            None => panic!("Fatal error: Index out of bounds"),
        }
    }
    fn ts_elems(&self) -> impl Iterator<Item = C::Element> + '_ {
        self.elems.iter().cloned()
    }
    fn ts_count(&self) -> i64 {
        self.elems.len() as i64
    }
}

impl<C: Collection + ?Sized> BidirectionalCollection for Slice<C> {
    #[track_caller]
    fn index__before(&self, i: C::Index) -> C::Index {
        match self.pos(i).checked_sub(1) {
            Some(p) => self.idx[p],
            None => panic!("Fatal error: Can't move before startIndex"),
        }
    }
}

impl<C: Collection + ?Sized> RandomAccessCollection for Slice<C> {}

impl<C: Collection + ?Sized> IntoIterator for Slice<C> {
    type Item = C::Element;
    type IntoIter = std::vec::IntoIter<C::Element>;
    fn into_iter(self) -> Self::IntoIter {
        self.elems.into_iter()
    }
}

impl<'a, C: Collection + ?Sized> IntoIterator for &'a Slice<C> {
    type Item = C::Element;
    type IntoIter = std::iter::Cloned<std::slice::Iter<'a, C::Element>>;
    fn into_iter(self) -> Self::IntoIter {
        self.elems.iter().cloned()
    }
}

impl<C: Collection + ?Sized> crate::sequence::ToSwiftArray for Slice<C> {
    type Element = C::Element;
    fn ts_to_array(&self) -> Vec<C::Element> {
        self.elems.clone()
    }
}

impl<C: Collection + ?Sized> PartialEq for Slice<C>
where
    C::Element: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.elems == other.elems
    }
}

impl<C: Collection + ?Sized> std::fmt::Debug for Slice<C>
where
    C::Element: std::fmt::Debug,
{
    default fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(&self.elems).finish()
    }
}

/// A slice of a String (its `SubSequence` in an `extension Collection`) prints as the text it
/// holds, like a Substring; a slice of a `[Character]` stays a list.
impl std::fmt::Debug for Slice<String> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s: String = self.elems.iter().map(|c| c.as_str()).collect();
        std::fmt::Debug::fmt(&s, f)
    }
}

/// (`print(s.chunked(2)[0])` shows the text, as a Substring's description does)
impl std::fmt::Display for Slice<String> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.elems.iter().try_for_each(|c| f.write_str(c.as_str()))
    }
}

impl<C: Collection + ?Sized> crate::describe::CharacterSequence for Slice<C>
where
    [C::Element]: crate::describe::CharacterSequence,
{
    fn ts_push_chars(&self, out: &mut String) {
        self.elems.as_slice().ts_push_chars(out)
    }
}

/// The ranges a collection's range subscript takes: `a..<b`, `a...b`, `a...`, `..<b` and `...b`
/// of its indices.
pub trait SliceBounds<I> {
    /// The half-open positions the range covers in `c`.
    fn ts_slice_bounds<C: Collection<Index = I> + ?Sized>(self, c: &C) -> (I, I);
}

impl<I> SliceBounds<I> for std::ops::Range<I> {
    fn ts_slice_bounds<C: Collection<Index = I> + ?Sized>(self, _: &C) -> (I, I) {
        (self.start, self.end)
    }
}
impl<I: Copy> SliceBounds<I> for std::ops::RangeInclusive<I> {
    fn ts_slice_bounds<C: Collection<Index = I> + ?Sized>(self, c: &C) -> (I, I) {
        (*self.start(), c.index__after(*self.end()))
    }
}
impl<I> SliceBounds<I> for std::ops::RangeFrom<I> {
    fn ts_slice_bounds<C: Collection<Index = I> + ?Sized>(self, c: &C) -> (I, I) {
        (self.start, c.endIndex())
    }
}
impl<I> SliceBounds<I> for std::ops::RangeTo<I> {
    fn ts_slice_bounds<C: Collection<Index = I> + ?Sized>(self, c: &C) -> (I, I) {
        (c.startIndex(), self.end)
    }
}
impl<I> SliceBounds<I> for std::ops::RangeToInclusive<I> {
    fn ts_slice_bounds<C: Collection<Index = I> + ?Sized>(self, c: &C) -> (I, I) {
        (c.startIndex(), c.index__after(self.end))
    }
}

/// `c[r]` with a range of `c`'s indices: a [`Slice`] of a collection.
#[track_caller]
pub fn ts_slice<C: Collection + ?Sized, R: SliceBounds<C::Index>>(c: &C, r: R) -> Slice<C> {
    let (start, end) = r.ts_slice_bounds(c);
    Slice::new(c, start, end)
}

/// Swift `IndexingIterator<C>` as a type, which is what `makeIterator()` returns for an Array, a
/// String or the program's own collection: an iterator over a copy of the elements.
pub type IndexingIter<C> = std::vec::IntoIter<<C as Collection>::Element>;

// ─────────────────────────────────────────── std collections

// A `borrowing c: C` parameter is a `&C`, and an object of a class is reached through its
// `Rc<C>`: both are collections of the same elements.
macro_rules! forwarded_collection {
    ($t:ty) => {
        impl<C: Collection + ?Sized> Collection for $t {
            type Element = C::Element;
            type Index = C::Index;
            fn startIndex(&self) -> C::Index {
                (**self).startIndex()
            }
            fn endIndex(&self) -> C::Index {
                (**self).endIndex()
            }
            fn index__after(&self, i: C::Index) -> C::Index {
                (**self).index__after(i)
            }
            fn ts_subscript(&self, i: C::Index) -> C::Element {
                (**self).ts_subscript(i)
            }
            fn ts_elems(&self) -> impl Iterator<Item = C::Element> + '_ {
                (**self).ts_elems()
            }
            fn ts_count(&self) -> i64 {
                (**self).ts_count()
            }
            fn index___offsetBy(&self, i: C::Index, n: i64) -> C::Index {
                (**self).index___offsetBy(i, n)
            }
            fn distance__from_to(&self, a: C::Index, b: C::Index) -> i64 {
                (**self).distance__from_to(a, b)
            }
            fn ts_index_back(&self, i: C::Index, n: i64) -> C::Index {
                (**self).ts_index_back(i, n)
            }
        }
        impl<C: BidirectionalCollection + ?Sized> BidirectionalCollection for $t {
            fn index__before(&self, i: C::Index) -> C::Index {
                (**self).index__before(i)
            }
        }
        impl<C: RandomAccessCollection + ?Sized> RandomAccessCollection for $t {}
    };
}
forwarded_collection!(&C);
forwarded_collection!(std::rc::Rc<C>);

/// Offset indices over a slice of elements (`Vec`, `ArraySlice`): `start..start + len`.
macro_rules! offset_collection {
    ($ty:ty, $base:expr) => {
        impl<T: Clone + 'static> Collection for $ty {
            type Element = T;
            type Index = i64;
            fn startIndex(&self) -> i64 {
                $base(self).0
            }
            fn endIndex(&self) -> i64 {
                let (s, es) = $base(self);
                s + es.len() as i64
            }
            fn index__after(&self, i: i64) -> i64 {
                i + 1
            }
            #[track_caller]
            fn ts_subscript(&self, i: i64) -> T {
                let (s, es) = $base(self);
                es[crate::util::index(i - s, es.len())].clone()
            }
            fn ts_elems(&self) -> impl Iterator<Item = T> + '_ {
                $base(self).1.iter().cloned()
            }
            fn ts_count(&self) -> i64 {
                $base(self).1.len() as i64
            }
            fn isEmpty(&self) -> bool {
                $base(self).1.is_empty()
            }
            fn index___offsetBy(&self, i: i64, n: i64) -> i64 {
                i + n
            }
            fn distance__from_to(&self, a: i64, b: i64) -> i64 {
                b - a
            }
            fn ts_index_back(&self, i: i64, n: i64) -> i64 {
                i - n
            }
        }
        impl<T: Clone + 'static> BidirectionalCollection for $ty {
            fn index__before(&self, i: i64) -> i64 {
                i - 1
            }
        }
        impl<T: Clone + 'static> RandomAccessCollection for $ty {}
    };
}
fn vec_base<T>(v: &Vec<T>) -> (i64, &[T]) {
    (0, v.as_slice())
}
fn slice_base<T>(v: &ArraySlice<T>) -> (i64, &[T]) {
    crate::slice::slice_parts(v)
}
offset_collection!(Vec<T>, vec_base);
offset_collection!(ArraySlice<T>, slice_base);

impl<T: Clone + 'static> MutableCollection for Vec<T> {
    #[track_caller]
    fn ts_subscript_set(&mut self, i: i64, value: T) {
        let n = self.len();
        self[crate::util::index(i, n)] = value;
    }
    #[track_caller]
    fn swapAt(&mut self, i: i64, j: i64) {
        let n = self.len();
        self.swap(crate::util::index(i, n), crate::util::index(j, n));
    }
}

impl<T: Clone + 'static> RangeReplaceableCollection for Vec<T> {
    fn ts_rrc_empty() -> Self {
        Vec::new()
    }
    #[track_caller]
    fn replaceSubrange___with(&mut self, r: std::ops::Range<i64>, xs: Vec<T>) {
        if r.start < 0 || r.start > r.end || r.end > self.len() as i64 {
            panic!("Fatal error: Range out of bounds");
        }
        self.splice(r.start as usize..r.end as usize, xs);
    }
    fn ts_append(&mut self, x: T) {
        self.push(x)
    }
    #[track_caller]
    fn insert___at(&mut self, x: T, i: i64) {
        crate::array::SwiftArray::insert___at(self, x, i)
    }
    #[track_caller]
    fn remove__at(&mut self, i: i64) -> T {
        crate::array::SwiftArray::remove__at(self, i)
    }
}

impl Collection for String {
    type Element = Character;
    type Index = i64;
    fn startIndex(&self) -> i64 {
        0
    }
    fn endIndex(&self) -> i64 {
        crate::string::SwiftString::ts_count(self.as_str())
    }
    fn index__after(&self, i: i64) -> i64 {
        i + 1
    }
    #[track_caller]
    fn ts_subscript(&self, i: i64) -> Character {
        crate::subscript::SubscriptGet::ts_get(self, i)
    }
    fn ts_elems(&self) -> impl Iterator<Item = Character> + '_ {
        crate::sequence::SwiftElements::<crate::sequence::kind::Text>::ts_elems(self.as_str())
    }
    fn ts_count(&self) -> i64 {
        crate::string::SwiftString::ts_count(self.as_str())
    }
    fn isEmpty(&self) -> bool {
        self.is_empty()
    }
    fn index___offsetBy(&self, i: i64, n: i64) -> i64 {
        i + n
    }
    fn distance__from_to(&self, a: i64, b: i64) -> i64 {
        b - a
    }
    fn ts_index_back(&self, i: i64, n: i64) -> i64 {
        i - n
    }
}
impl BidirectionalCollection for String {
    fn index__before(&self, i: i64) -> i64 {
        i - 1
    }
}
impl RangeReplaceableCollection for String {
    fn ts_rrc_empty() -> Self {
        String::new()
    }
    #[track_caller]
    fn replaceSubrange___with(&mut self, r: std::ops::Range<i64>, xs: Vec<Character>) {
        let text: String = xs.iter().map(|c| c.as_str()).collect();
        crate::string::SwiftStringMut::replaceSubrange___with(self, r, text)
    }
    fn ts_append(&mut self, x: Character) {
        self.push_str(x.as_str())
    }
    #[track_caller]
    fn insert___at(&mut self, x: Character, i: i64) {
        crate::string::SwiftStringMut::insert___at(self, x, i)
    }
    #[track_caller]
    fn remove__at(&mut self, i: i64) -> Character {
        crate::string::SwiftStringMut::remove__at(self, i)
    }
}

/// A position in a hashed collection's iteration order (stable while it is not mutated).
macro_rules! hashed_collection {
    ($ty:ty, [$($g:tt)*], $elem:ty, $nth:expr, $elems:expr) => {
        impl<$($g)*> Collection for $ty {
            type Element = $elem;
            type Index = i64;
            fn startIndex(&self) -> i64 {
                0
            }
            fn endIndex(&self) -> i64 {
                self.len() as i64
            }
            fn index__after(&self, i: i64) -> i64 {
                i + 1
            }
            #[track_caller]
            fn ts_subscript(&self, i: i64) -> $elem {
                if i < 0 {
                    panic!("Fatal error: Index out of range");
                }
                $nth(self, i as usize).unwrap_or_else(|| panic!("Fatal error: Index out of range"))
            }
            fn ts_elems(&self) -> impl Iterator<Item = $elem> + '_ {
                // in iteration order, which is the order of the indices (`$nth`), in one pass
                $elems(self)
            }
            fn ts_count(&self) -> i64 {
                self.len() as i64
            }
            fn isEmpty(&self) -> bool {
                self.is_empty()
            }
            fn index___offsetBy(&self, i: i64, n: i64) -> i64 {
                i + n
            }
            fn distance__from_to(&self, a: i64, b: i64) -> i64 {
                b - a
            }
        }
    };
}
fn map_nth<K: Clone, V: Clone>(m: &HashMap<K, V>, i: usize) -> Option<(K, V)> {
    m.iter().nth(i).map(|(k, v)| (k.clone(), v.clone()))
}
fn set_nth<T: Clone>(s: &HashSet<T>, i: usize) -> Option<T> {
    s.iter().nth(i).cloned()
}
fn map_elems<K: Clone, V: Clone>(m: &HashMap<K, V>) -> impl Iterator<Item = (K, V)> + '_ {
    m.iter().map(|(k, v)| (k.clone(), v.clone()))
}
fn set_elems<T: Clone>(s: &HashSet<T>) -> impl Iterator<Item = T> + '_ {
    s.iter().cloned()
}
hashed_collection!(HashMap<K, V>, [K: Clone + Eq + Hash + 'static, V: Clone + 'static], (K, V), map_nth, map_elems);
hashed_collection!(HashSet<T>, [T: Clone + Eq + Hash + 'static], T, set_nth, set_elems);

/// A range's index is its element: `startIndex` is the lower bound.
macro_rules! range_collection {
    ($($t:ty),*) => {$(
        impl Collection for std::ops::Range<$t> {
            type Element = $t;
            type Index = $t;
            fn startIndex(&self) -> $t {
                self.start
            }
            fn endIndex(&self) -> $t {
                self.end.max(self.start)
            }
            fn index__after(&self, i: $t) -> $t {
                i + 1
            }
            #[track_caller]
            fn ts_subscript(&self, i: $t) -> $t {
                if i < self.start || i >= self.end {
                    panic!("Fatal error: Index out of range");
                }
                i
            }
            fn ts_elems(&self) -> impl Iterator<Item = $t> + '_ {
                self.clone()
            }
            fn ts_count(&self) -> i64 {
                (self.end as i128 - self.start as i128).max(0) as i64
            }
            fn index___offsetBy(&self, i: $t, n: i64) -> $t {
                (i as i64 + n) as $t
            }
            fn distance__from_to(&self, a: $t, b: $t) -> i64 {
                b as i64 - a as i64
            }
            fn ts_index_back(&self, i: $t, n: i64) -> $t {
                (i as i64 - n) as $t
            }
        }
        impl BidirectionalCollection for std::ops::Range<$t> {
            fn index__before(&self, i: $t) -> $t {
                i - 1
            }
        }
        impl RandomAccessCollection for std::ops::Range<$t> {}
        // Swift's `ClosedRange<Int>.Index` is an enum with a past-the-end case; here it is the
        // element, with `endIndex` one past the upper bound
        impl Collection for std::ops::RangeInclusive<$t> {
            type Element = $t;
            type Index = i128;
            fn startIndex(&self) -> i128 {
                *self.start() as i128
            }
            fn endIndex(&self) -> i128 {
                (*self.end() as i128 + 1).max(*self.start() as i128)
            }
            fn index__after(&self, i: i128) -> i128 {
                i + 1
            }
            #[track_caller]
            fn ts_subscript(&self, i: i128) -> $t {
                if i < *self.start() as i128 || i > *self.end() as i128 {
                    panic!("Fatal error: Index out of range");
                }
                i as $t
            }
            fn ts_elems(&self) -> impl Iterator<Item = $t> + '_ {
                self.clone()
            }
            fn ts_count(&self) -> i64 {
                (*self.end() as i128 - *self.start() as i128 + 1).max(0) as i64
            }
            fn index___offsetBy(&self, i: i128, n: i64) -> i128 {
                i + n as i128
            }
            fn distance__from_to(&self, a: i128, b: i128) -> i64 {
                (b - a) as i64
            }
            fn ts_index_back(&self, i: i128, n: i64) -> i128 {
                i - n as i128
            }
        }
        impl BidirectionalCollection for std::ops::RangeInclusive<$t> {
            fn index__before(&self, i: i128) -> i128 {
                i - 1
            }
        }
        impl RandomAccessCollection for std::ops::RangeInclusive<$t> {}
    )*};
}
range_collection!(i64, i32, i16, i8, u64, u32, u16, u8, usize);

#[cfg(test)]
mod tests {
    use super::*;

    fn middle<C: Collection>(c: C) -> Option<C::Element> {
        if c.isEmpty() {
            return None;
        }
        let i = c.index___offsetBy(c.startIndex(), c.ts_count() / 2);
        Some(c.ts_subscript(i))
    }

    #[test]
    fn generic_middle() {
        assert_eq!(middle(vec![1, 2, 3]), Some(2));
        assert_eq!(middle(String::from("abcde")), Some(Character::from('c')));
        assert_eq!(middle(10..20i64), Some(15));
        assert_eq!(middle(1..=3i64), Some(2));
        assert_eq!(middle(Vec::<i64>::new()), None);
        let s: HashSet<i64> = [7].into_iter().collect();
        assert_eq!(middle(s), Some(7));
    }

    #[test]
    #[allow(clippy::reversed_empty_ranges)] // the empty range is the point
    fn indices_and_searches() {
        let v = vec![3, 1, 3];
        assert_eq!(Collection::indices(&v), vec![0, 1, 2]);
        assert_eq!(Collection::firstIndex__of(&v, 3), Some(0));
        assert_eq!(BidirectionalCollection::lastIndex__of(&v, 3), Some(2));
        assert_eq!(Collection::ts_count(&(1..=0i64)), 0);
        assert_eq!(BidirectionalCollection::ts_last(&(1..=4i64)), Some(4));
        let it: Vec<i64> = IndexingIterator::new(vec![1, 2]).collect();
        assert_eq!(it, vec![1, 2]);
    }
}

/// Swift `String(c)` of a collection of `Character`s that is not a Rust sequence (an opaque
/// `some Collection<Character>`, which may be a `String`): its characters, joined.
pub fn ts_string_of_chars<C: Collection<Element = crate::character::Character> + ?Sized>(c: &C) -> String {
    let mut s = String::new();
    for ch in c.ts_elems() {
        s.push_str(ch.as_str());
    }
    s
}
