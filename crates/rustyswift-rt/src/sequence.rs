//! Swift `Sequence` / `Collection` algorithms for arrays (`[T]`, so also `Vec<T>`
//! and `[T; N]` through autoderef) and for any cloneable Rust iterator,
//! including Swift ranges (`Range<i64>`, `RangeInclusive<i64>`).
//!
//! Closure convention: element closures (`map`, `filter`, `forEach`,
//! `contains(where:)`, …) receive each element **by value**, as a clone, which
//! is Swift's copy semantics. Comparator closures (`sorted(by:)`, `min(by:)`,
//! `max(by:)`, `sort(by:)`) receive `(&T, &T)` so that sorting does not clone.
//!
//! Every method that returns a collection returns an owned `Vec` (Swift `Array`).

use std::borrow::Borrow;
use std::cmp::Ordering;

/// Turns a Swift `areInIncreasingOrder` predicate into an `Ordering` for `sort_by`.
pub(crate) fn ordering_from<T, F: FnMut(&T, &T) -> bool>(f: &mut F, a: &T, b: &T) -> Ordering {
    if f(a, b) {
        Ordering::Less
    } else if f(b, a) {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// `PartialOrd` → total order for `sorted()`/`sort()` (incomparable values, such as NaN, count as equal).
pub(crate) fn partial<T: PartialOrd>(a: &T, b: &T) -> Ordering {
    a.partial_cmp(b).unwrap_or(Ordering::Equal)
}

/// Methods shared by every Swift sequence (arrays, iterators, strings, dictionaries), expanded in
/// [`SwiftSequence`]. Expanded inside a trait that has `type Element`,
/// `fn ts_elems(&self)` and `fn ts_first_element(&self)`.
macro_rules! seq_core {
    () => {
        /// Swift `forEach(_:)`.
        fn forEach<F: FnMut(Self::Element)>(&self, f: F) {
            // (an iterator is not advanced past an element whose closure threw)
            $crate::errors::ts_until_stopped(self.ts_elems()).for_each(f)
        }
        /// Swift `map(_:)` (renamed: collides with `Iterator::map`). Returns an Array.
        fn ts_map<U, F: FnMut(Self::Element) -> U>(&self, f: F) -> Vec<U> {
            $crate::errors::ts_until_stopped(self.ts_elems()).map(f).collect()
        }
        /// Swift `compactMap(_:)`.
        fn compactMap<U, F: FnMut(Self::Element) -> Option<U>>(&self, f: F) -> Vec<U> {
            $crate::errors::ts_until_stopped(self.ts_elems()).filter_map(f).collect()
        }
        /// Swift `flatMap(_:)` (the closure returns a sequence).
        fn flatMap<S: IntoIterator, F: FnMut(Self::Element) -> S>(&self, f: F) -> Vec<S::Item> {
            self.ts_elems().flat_map(f).collect()
        }
        /// Swift `reduce(_:_:)` (renamed: collides with `Iterator::reduce`).
        fn ts_reduce<U, F: FnMut(U, Self::Element) -> U>(&self, initial: U, f: F) -> U {
            self.ts_elems().fold(initial, f)
        }
        /// Swift `reduce(into:_:)`. The closure receives the accumulator as `&mut U` (Swift `inout`).
        fn reduce__into_<U, F: FnMut(&mut U, Self::Element)>(&self, initial: U, mut f: F) -> U {
            let mut acc = initial;
            for e in self.ts_elems() {
                f(&mut acc, e);
            }
            acc
        }
        /// Swift `enumerated()`, giving `(offset, element)` pairs (`.offset`/`.element` via [`SwiftPair`](crate::tuple::SwiftPair)).
        fn enumerated(&self) -> Vec<(i64, Self::Element)> {
            self.ts_elems().enumerate().map(|(i, e)| (i as i64, e)).collect()
        }
        /// Swift `contains(where:)`.
        fn contains__where<F: FnMut(Self::Element) -> bool>(&self, f: F) -> bool {
            self.ts_elems().any(f)
        }
        /// Swift `allSatisfy(_:)`.
        fn allSatisfy<F: FnMut(Self::Element) -> bool>(&self, f: F) -> bool {
            self.ts_elems().all(f)
        }
        /// Swift `first(where:)`.
        fn first__where<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Option<Self::Element>
        where
            Self::Element: Clone,
        {
            self.ts_elems().find(|e| f(e.clone()))
        }
        /// Swift `firstIndex(where:)`.
        fn firstIndex__where<F: FnMut(Self::Element) -> bool>(&self, f: F) -> Option<i64> {
            self.ts_elems().position(f).map(|i| i as i64)
        }
        /// Swift `count(where:)`.
        fn count__where<F: FnMut(Self::Element) -> bool>(&self, f: F) -> i64 {
            self.ts_elems().map(f).filter(|b| *b).count() as i64
        }
        /// Swift `min()` (renamed: collides with `Ord::min`/`Iterator::min`). The first minimal element.
        fn ts_min(&self) -> Option<Self::Element>
        where
            Self::Element: PartialOrd,
        {
            use std::cmp::Ordering;
            self.ts_elems().fold(None, |m, e| match m {
                Some(m) if e.partial_cmp(&m) != Some(Ordering::Less) => Some(m),
                _ => Some(e),
            })
        }
        /// Swift `max()` (renamed: collides with `Ord::max`/`Iterator::max`). The first maximal element.
        fn ts_max(&self) -> Option<Self::Element>
        where
            Self::Element: PartialOrd,
        {
            use std::cmp::Ordering;
            self.ts_elems().fold(None, |m, e| match m {
                Some(m) if m.partial_cmp(&e) != Some(Ordering::Less) => Some(m),
                _ => Some(e),
            })
        }
        /// Swift `min(by:)`. The closure is `areInIncreasingOrder(&a, &b)`.
        fn min__by<F: FnMut(&Self::Element, &Self::Element) -> bool>(&self, mut f: F) -> Option<Self::Element> {
            self.ts_elems().fold(None, |m, e| match m {
                Some(m) if !f(&e, &m) => Some(m),
                _ => Some(e),
            })
        }
        /// Swift `max(by:)`. The closure is `areInIncreasingOrder(&a, &b)`.
        fn max__by<F: FnMut(&Self::Element, &Self::Element) -> bool>(&self, mut f: F) -> Option<Self::Element> {
            self.ts_elems().fold(None, |m, e| match m {
                Some(m) if !f(&m, &e) => Some(m),
                _ => Some(e),
            })
        }
        /// Swift `sorted()` (stable; `PartialOrd`, so `[Double]` works).
        fn sorted(&self) -> Vec<Self::Element>
        where
            Self::Element: PartialOrd,
        {
            let mut v: Vec<_> = self.ts_elems().collect();
            v.sort_by($crate::sequence::partial);
            v
        }
        /// Swift `sorted(by:)` (stable). The closure is `areInIncreasingOrder(&a, &b)`.
        fn sorted__by<F: FnMut(&Self::Element, &Self::Element) -> bool>(&self, mut f: F) -> Vec<Self::Element> {
            let mut v: Vec<_> = self.ts_elems().collect();
            v.sort_by(|a, b| $crate::sequence::ordering_from(&mut f, a, b));
            v
        }
        /// Swift `first` (renamed: collides with slice `first()`, which returns `Option<&T>`).
        fn ts_first(&self) -> Option<Self::Element> {
            self.ts_first_element()
        }
        /// Swift `makeIterator()`: an iterator over a copy of the elements, whose `next()`
        /// returns each in turn and then `nil`.
        fn makeIterator(&self) -> std::vec::IntoIter<Self::Element> {
            self.ts_elems().collect::<Vec<_>>().into_iter()
        }
    };
}

/// Element-equality searches (arrays and iterators, not strings or dictionaries).
macro_rules! seq_search {
    () => {
        /// Swift `contains(_:)` (renamed: collides with slice/range `contains(&T)`).
        /// Accepts `T` or `&T` (`borrow x`).
        fn ts_contains<Q: Borrow<Self::Element>>(&self, x: Q) -> bool
        where
            Self::Element: PartialEq,
        {
            let x = x.borrow();
            self.ts_elems().any(|e| &e == x)
        }
        /// Swift `firstIndex(of:)`.
        fn firstIndex__of<Q: Borrow<Self::Element>>(&self, x: Q) -> Option<i64>
        where
            Self::Element: PartialEq,
        {
            let x = x.borrow();
            self.ts_elems().position(|e| &e == x).map(|i| i as i64)
        }
        /// Swift `index(of:)` (deprecated alias of `firstIndex(of:)`).
        fn index__of<Q: Borrow<Self::Element>>(&self, x: Q) -> Option<i64>
        where
            Self::Element: PartialEq,
        {
            self.firstIndex__of(x)
        }
        /// Swift `lastIndex(of:)`.
        fn lastIndex__of<Q: Borrow<Self::Element>>(&self, x: Q) -> Option<i64>
        where
            Self::Element: PartialEq,
        {
            let x = x.borrow();
            let mut last = None;
            for (i, e) in self.ts_elems().enumerate() {
                if &e == x {
                    last = Some(i as i64);
                }
            }
            last
        }
        /// Swift `starts(with:)`. Accepts any sequence of `T` or `&T`.
        fn starts__with<S>(&self, prefix: S) -> bool
        where
            S: IntoIterator,
            S::Item: Borrow<Self::Element>,
            Self::Element: PartialEq,
        {
            let mut it = self.ts_elems();
            prefix.into_iter().all(|p| it.next().is_some_and(|e| &e == p.borrow()))
        }
        /// Swift `split(separator:)` on an array: the pieces between separators,
        /// empty pieces omitted. Returns an Array of Arrays.
        fn split__separator<Q: Borrow<Self::Element>>(&self, separator: Q) -> Vec<Vec<Self::Element>>
        where
            Self::Element: PartialEq,
        {
            let sep = separator.borrow();
            $crate::sequence::split_impl(self.ts_elems(), |e| e == sep, i64::MAX, true)
        }
        /// Swift `split(separator:maxSplits:)`.
        #[track_caller]
        fn split__separator_maxSplits<Q: Borrow<Self::Element>>(&self, separator: Q, maxSplits: i64) -> Vec<Vec<Self::Element>>
        where
            Self::Element: PartialEq,
        {
            let sep = separator.borrow();
            $crate::sequence::split_impl(self.ts_elems(), |e| e == sep, maxSplits, true)
        }
        /// Swift `split(separator:omittingEmptySubsequences:)`.
        fn split__separator_omittingEmptySubsequences<Q: Borrow<Self::Element>>(
            &self,
            separator: Q,
            omittingEmptySubsequences: bool,
        ) -> Vec<Vec<Self::Element>>
        where
            Self::Element: PartialEq,
        {
            let sep = separator.borrow();
            $crate::sequence::split_impl(self.ts_elems(), |e| e == sep, i64::MAX, omittingEmptySubsequences)
        }
        /// Swift `split(separator:maxSplits:omittingEmptySubsequences:)`.
        #[track_caller]
        fn split__separator_maxSplits_omittingEmptySubsequences<Q: Borrow<Self::Element>>(
            &self,
            separator: Q,
            maxSplits: i64,
            omittingEmptySubsequences: bool,
        ) -> Vec<Vec<Self::Element>>
        where
            Self::Element: PartialEq,
        {
            let sep = separator.borrow();
            $crate::sequence::split_impl(self.ts_elems(), |e| e == sep, maxSplits, omittingEmptySubsequences)
        }
        /// Swift `lexicographicallyPrecedes(_:)`: the first unequal pair decides; a proper
        /// prefix precedes.
        fn lexicographicallyPrecedes<S>(&self, other: S) -> bool
        where
            S: IntoIterator,
            S::Item: Borrow<Self::Element>,
            Self::Element: PartialOrd,
        {
            let mut it = self.ts_elems();
            let mut ot = other.into_iter();
            loop {
                match (it.next(), ot.next()) {
                    (_, None) => return false,
                    (None, Some(_)) => return true,
                    (Some(a), Some(b)) => {
                        let b = b.borrow();
                        if &a < b {
                            return true;
                        }
                        if b < &a {
                            return false;
                        }
                    }
                }
            }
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
    };
}

/// Array-returning slicing algorithms (arrays and iterators; strings have String-returning versions).
macro_rules! seq_array_like {
    () => {
        /// Swift `filter(_:)` (renamed: collides with `Iterator::filter`/`Option::filter`). Returns an Array.
        fn ts_filter<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Vec<Self::Element>
        where
            Self::Element: Clone,
        {
            $crate::errors::ts_until_stopped(self.ts_elems()).filter(|e| f(e.clone())).collect()
        }
        /// Swift `reversed()`. Returns an Array.
        fn reversed(&self) -> Vec<Self::Element> {
            let mut v: Vec<_> = self.ts_elems().collect();
            v.reverse();
            v
        }
        /// Swift `prefix(_:)`: at most the first `n` elements.
        #[track_caller]
        fn prefix(&self, n: i64) -> Vec<Self::Element> {
            let n = $crate::util::count(n, "take");
            self.ts_elems().take(n).collect()
        }
        /// Swift `suffix(_:)`: at most the last `n` elements.
        #[track_caller]
        fn suffix(&self, n: i64) -> Vec<Self::Element> {
            let n = $crate::util::count(n, "take");
            let mut v: Vec<_> = self.ts_elems().collect();
            let k = v.len().saturating_sub(n);
            v.drain(..k);
            v
        }
        /// Swift `dropFirst()`.
        fn dropFirst(&self) -> Vec<Self::Element> {
            self.ts_elems().skip(1).collect()
        }
        /// Swift `dropFirst(_:)` (arity overload: the compiler renames 1-argument `dropFirst`).
        #[track_caller]
        fn ts_dropFirst_1(&self, n: i64) -> Vec<Self::Element> {
            let n = $crate::util::count(n, "drop");
            self.ts_elems().skip(n).collect()
        }
        /// Swift `dropLast()`.
        fn dropLast(&self) -> Vec<Self::Element> {
            self.ts_all_but_last()
        }
        /// Swift `dropLast(_:)` (arity overload: the compiler renames 1-argument `dropLast`).
        #[track_caller]
        fn ts_dropLast_1(&self, n: i64) -> Vec<Self::Element> {
            let n = $crate::util::count(n, "drop");
            let mut v: Vec<_> = self.ts_elems().collect();
            v.truncate(v.len().saturating_sub(n));
            v
        }
        /// Swift `prefix(while:)`: the longest prefix whose elements satisfy the predicate.
        fn prefix__while<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Vec<Self::Element>
        where
            Self::Element: Clone,
        {
            self.ts_elems().take_while(|e| f(e.clone())).collect()
        }
        /// Swift `drop(while:)`: everything after the longest prefix that satisfies the predicate.
        fn drop__while<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Vec<Self::Element>
        where
            Self::Element: Clone,
        {
            self.ts_elems().skip_while(|e| f(e.clone())).collect()
        }
        /// Swift `split(whereSeparator:)` on an array (empty pieces omitted).
        fn split__whereSeparator<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Vec<Vec<Self::Element>>
        where
            Self::Element: Clone,
        {
            $crate::sequence::split_impl(self.ts_elems(), |e| f(e.clone()), i64::MAX, true)
        }
        /// Swift `split(maxSplits:omittingEmptySubsequences:whereSeparator:)`.
        #[track_caller]
        fn split__maxSplits_omittingEmptySubsequences_whereSeparator<F: FnMut(Self::Element) -> bool>(
            &self,
            maxSplits: i64,
            omittingEmptySubsequences: bool,
            mut f: F,
        ) -> Vec<Vec<Self::Element>>
        where
            Self::Element: Clone,
        {
            $crate::sequence::split_impl(self.ts_elems(), |e| f(e.clone()), maxSplits, omittingEmptySubsequences)
        }
        /// Swift `split(maxSplits:whereSeparator:)`.
        #[track_caller]
        fn split__maxSplits_whereSeparator<F: FnMut(Self::Element) -> bool>(&self, maxSplits: i64, mut f: F) -> Vec<Vec<Self::Element>>
        where
            Self::Element: Clone,
        {
            $crate::sequence::split_impl(self.ts_elems(), |e| f(e.clone()), maxSplits, true)
        }
        /// Swift `split(omittingEmptySubsequences:whereSeparator:)`.
        fn split__omittingEmptySubsequences_whereSeparator<F: FnMut(Self::Element) -> bool>(
            &self,
            omittingEmptySubsequences: bool,
            mut f: F,
        ) -> Vec<Vec<Self::Element>>
        where
            Self::Element: Clone,
        {
            $crate::sequence::split_impl(self.ts_elems(), |e| f(e.clone()), i64::MAX, omittingEmptySubsequences)
        }
        /// swift-algorithms `chunks(ofCount:)`: consecutive Arrays of `n`
        /// elements (the last one may be shorter).
        #[track_caller]
        fn chunks__ofCount(&self, n: i64) -> Vec<Vec<Self::Element>> {
            if n <= 0 {
                panic!("Fatal error: chunks(ofCount:) needs a count greater than 0");
            }
            let n = n as usize;
            let mut out: Vec<Vec<Self::Element>> = Vec::new();
            for e in self.ts_elems() {
                match out.last_mut() {
                    Some(c) if c.len() < n => c.push(e),
                    _ => out.push(vec![e]),
                }
            }
            out
        }
        /// Swift `last(where:)`.
        fn last__where<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Option<Self::Element>
        where
            Self::Element: Clone,
        {
            self.ts_elems().filter(|e| f(e.clone())).last()
        }
        /// Swift `last` (renamed: collides with slice `last()` and `Iterator::last`).
        fn ts_last(&self) -> Option<Self::Element> {
            self.ts_last_element()
        }
        /// Swift `lastIndex(where:)`.
        fn lastIndex__where<F: FnMut(Self::Element) -> bool>(&self, mut f: F) -> Option<i64> {
            let mut last = None;
            for (i, e) in self.ts_elems().enumerate() {
                if f(e) {
                    last = Some(i as i64);
                }
            }
            last
        }
    };
}


/// Swift's `split`: pieces between elements matching `is_sep`, at most
/// `max_splits` splits, empty pieces dropped when `omit_empty`.
#[track_caller]
pub(crate) fn split_impl<T>(
    elems: impl Iterator<Item = T>,
    mut is_sep: impl FnMut(&T) -> bool,
    max_splits: i64,
    omit_empty: bool,
) -> Vec<Vec<T>> {
    if max_splits < 0 {
        panic!("Fatal error: Must take zero or more splits");
    }
    let mut out = Vec::new();
    let mut cur = Vec::new();
    let mut splits = 0i64;
    for e in elems {
        if splits < max_splits && is_sep(&e) {
            if !(omit_empty && cur.is_empty()) {
                out.push(std::mem::take(&mut cur));
                splits += 1;
            }
        } else {
            cur.push(e);
        }
    }
    if !(omit_empty && cur.is_empty()) {
        out.push(cur);
    }
    out
}

/// Swift `Array(seq)` / `Set(seq)` / `[T](seq)` source: anything whose
/// elements can be copied out into an Array. The compiler lowers `Array(x)` to
/// `::rustyswift_rt::ts_array(&x)` and `Set(x)` to `::rustyswift_rt::ts_set(&x)`
/// (the argument is borrowed and its elements cloned, as Swift copies).
pub trait ToSwiftArray {
    /// The element type.
    type Element;
    /// The elements, in order, as an Array.
    fn ts_to_array(&self) -> Vec<Self::Element>;
}
impl<T: Clone> ToSwiftArray for [T] {
    type Element = T;
    fn ts_to_array(&self) -> Vec<T> {
        self.to_vec()
    }
}
impl<T: Clone> ToSwiftArray for Vec<T> {
    type Element = T;
    fn ts_to_array(&self) -> Vec<T> {
        self.clone()
    }
}
impl<T: Clone> ToSwiftArray for crate::slice::ArraySlice<T> {
    type Element = T;
    fn ts_to_array(&self) -> Vec<T> {
        (**self).clone()
    }
}
impl<T: Clone, const N: usize> ToSwiftArray for [T; N] {
    type Element = T;
    fn ts_to_array(&self) -> Vec<T> {
        self.to_vec()
    }
}
impl<T> ToSwiftArray for std::ops::Range<T>
where
    std::ops::Range<T>: Iterator<Item = T> + Clone,
{
    type Element = T;
    fn ts_to_array(&self) -> Vec<T> {
        self.clone().collect()
    }
}
impl<T> ToSwiftArray for std::ops::RangeInclusive<T>
where
    std::ops::RangeInclusive<T>: Iterator<Item = T> + Clone,
{
    type Element = T;
    fn ts_to_array(&self) -> Vec<T> {
        self.clone().collect()
    }
}
impl ToSwiftArray for str {
    type Element = crate::character::Character;
    fn ts_to_array(&self) -> Vec<crate::character::Character> {
        crate::string::Characters::new(self).collect()
    }
}
impl ToSwiftArray for String {
    type Element = crate::character::Character;
    fn ts_to_array(&self) -> Vec<crate::character::Character> {
        self.as_str().ts_to_array()
    }
}
impl<T: Clone> ToSwiftArray for std::collections::HashSet<T> {
    type Element = T;
    fn ts_to_array(&self) -> Vec<T> {
        self.iter().cloned().collect()
    }
}
impl<K: Clone, V: Clone> ToSwiftArray for std::collections::HashMap<K, V> {
    type Element = (K, V);
    fn ts_to_array(&self) -> Vec<(K, V)> {
        self.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }
}
/// A class object (`Rc<C>`) that is a sequence: its storage's elements (#359).
impl<C: ToSwiftArray + ?Sized> ToSwiftArray for std::rc::Rc<C> {
    type Element = C::Element;
    fn ts_to_array(&self) -> Vec<C::Element> {
        (**self).ts_to_array()
    }
}
impl<S: ToSwiftArray + ?Sized> ToSwiftArray for &S {
    type Element = S::Element;
    fn ts_to_array(&self) -> Vec<S::Element> {
        (**self).ts_to_array()
    }
}
impl<S: ToSwiftArray + ?Sized> ToSwiftArray for &mut S {
    type Element = S::Element;
    fn ts_to_array(&self) -> Vec<S::Element> {
        (**self).ts_to_array()
    }
}

/// Swift `Array(seq)`: `::rustyswift_rt::ts_array(&seq)`.
pub fn ts_array<S: ToSwiftArray + ?Sized>(seq: &S) -> Vec<S::Element> {
    seq.ts_to_array()
}

/// Swift `Set(seq)`: `::rustyswift_rt::ts_set(&seq)`.
pub fn ts_set<S: ToSwiftArray + ?Sized>(seq: &S) -> std::collections::HashSet<S::Element>
where
    S::Element: Eq + std::hash::Hash,
{
    seq.ts_to_array().into_iter().collect()
}

/// Swift `Set(s)` for a sequence parameter `s` (seen through [`SeqOf`]): its elements, moved when
/// `s` owns them and copied when it borrows them (`borrow xs`).
#[inline(never)]
pub fn ts_sequence_set<S: IntoIterator>(s: S) -> std::collections::HashSet<S::Item>
where
    S::Item: Eq + std::hash::Hash,
{
    s.into_iter().collect()
}

/// Swift `joined()` / `joined(separator:)` on an Array of Arrays (flattening).
pub trait SwiftJoinedArrays {
    /// Swift `Element` of the inner arrays.
    type Element;
    /// Swift `joined()`: the inner arrays concatenated.
    fn joined(&self) -> Vec<Self::Element>;
    /// Swift `joined(separator:)`: the inner arrays concatenated with `separator` between them.
    fn joined__separator<S: IntoIterator>(&self, separator: S) -> Vec<Self::Element>
    where
        S::Item: Borrow<Self::Element>;
}
impl<T: Clone> SwiftJoinedArrays for [Vec<T>] {
    type Element = T;
    fn joined(&self) -> Vec<T> {
        self.concat()
    }
    fn joined__separator<S: IntoIterator>(&self, separator: S) -> Vec<T>
    where
        S::Item: Borrow<T>,
    {
        let sep: Vec<T> = separator.into_iter().map(|e| e.borrow().clone()).collect();
        let mut out = Vec::new();
        for (i, xs) in self.iter().enumerate() {
            if i > 0 {
                out.extend_from_slice(&sep);
            }
            out.extend_from_slice(xs);
        }
        out
    }
}

/// Swift `Collection` properties that need no `Clone`: `count`, `isEmpty`,
/// `indices`, `startIndex`, `endIndex`. Implemented for `[T]`, so it covers
/// `Vec<T>` and `[T; N]` through autoderef.
pub trait SwiftCollection {
    /// Swift `count` (renamed: collides with `Iterator::count`).
    fn ts_count(&self) -> i64;
    /// Swift `isEmpty`.
    fn isEmpty(&self) -> bool;
    /// Swift `indices` (`0..<count`).
    fn indices(&self) -> std::ops::Range<i64> {
        0..self.ts_count()
    }
    /// Swift `startIndex` (always 0 for arrays).
    fn startIndex(&self) -> i64 {
        0
    }
    /// Swift `endIndex` (= `count`).
    fn endIndex(&self) -> i64 {
        self.ts_count()
    }
    /// Swift `index(after:)`: `i + 1` (an Array's index is its offset; not bounds-checked, as in Swift).
    fn index__after(&self, i: i64) -> i64 {
        i + 1
    }
    /// Swift `index(before:)`: `i - 1`.
    fn index__before(&self, i: i64) -> i64 {
        i - 1
    }
    /// Swift `index(_:offsetBy:)`: `i + n`.
    fn index___offsetBy(&self, i: i64, n: i64) -> i64 {
        i + n
    }
    /// Swift `index(_:offsetBy:limitedBy:)`: `nil` when the offset passes `limit`.
    fn index___offsetBy_limitedBy(&self, i: i64, n: i64, limit: i64) -> Option<i64> {
        let l = limit - i;
        let past = if n > 0 { l >= 0 && l < n } else { l <= 0 && n < l };
        if past { None } else { Some(i + n) }
    }
    /// Swift `distance(from:to:)`: `j - i`.
    fn distance__from_to(&self, i: i64, j: i64) -> i64 {
        j - i
    }
    /// Swift `formIndex(after:)`.
    fn formIndex__after(&self, i: &mut i64) {
        *i += 1
    }
    /// Swift `formIndex(before:)`.
    fn formIndex__before(&self, i: &mut i64) {
        *i -= 1
    }
}

impl<T> SwiftCollection for [T] {
    fn ts_count(&self) -> i64 {
        self.len() as i64
    }
    fn isEmpty(&self) -> bool {
        self.is_empty()
    }
}

/// The kinds of receiver the runtime's sequence algorithms reach, one per impl of
/// [`SwiftElements`]: the kind is a type parameter so that a slice, every cloneable iterator, a
/// `Set`, a `Dictionary` and a `String` can each have their own impl of the one trait, which
/// Rust's coherence rules would refuse with a blanket impl over iterators beside them (#470).
/// Method calls infer it (`xs.ts_map(f)`): a receiver has one kind.
pub mod kind {
    /// `[T]` (so `Vec<T>`, `[T; N]` and slices by autoderef).
    pub enum Slice {}
    /// Every cloneable Rust iterator: Swift ranges, `xs.iter()`, `s.chars()`.
    pub enum Iter {}
    /// `HashSet` (Swift `Set`).
    pub enum Set {}
    /// `HashMap` (Swift `Dictionary`), as `(key, value)` pairs.
    pub enum Dictionary {}
    /// `str` (so `String`), as `Character`s.
    pub enum Text {}
    /// The program's own sequences (the compiler's impl) and `AnySequence`.
    pub enum Custom {}
    /// A sequence seen through a [`SequenceView`](super::SequenceView): a value of a generic
    /// `S: Sequence` ([`SeqRef`](super::SeqRef)) or `self` in an `extension Sequence`
    /// ([`ViewRef`](super::ViewRef)).
    pub enum View {}
    /// The kinds that also get the element searches and the Array-returning slicing algorithms
    /// ([`SwiftArrayLike`]); Sets, Dictionaries and Strings have their own versions.
    pub trait ArrayLike {}
    impl ArrayLike for Slice {}
    impl ArrayLike for Iter {}
    impl ArrayLike for Custom {}
    impl ArrayLike for View {}
}

/// A Swift sequence's elements, by value: the one source every runtime sequence algorithm reads
/// (#470). `K` is the receiver's [`kind`].
pub trait SwiftElements<K> {
    /// Swift `Element`.
    type Element;
    /// The elements, in order, by value (copies of a collection's, the remaining ones of an
    /// iterator, which is cloned so that it stays usable).
    fn ts_elems(&self) -> impl Iterator<Item = Self::Element> + '_;
    /// The first element (Swift `first`); a receiver may read it more directly.
    fn ts_first_element(&self) -> Option<Self::Element> {
        self.ts_elems().next()
    }
    /// The last element (Swift `last`).
    fn ts_last_element(&self) -> Option<Self::Element> {
        self.ts_elems().last()
    }
    /// Every element but the last (Swift `dropLast()`).
    fn ts_all_but_last(&self) -> Vec<Self::Element> {
        let mut v: Vec<_> = self.ts_elems().collect();
        v.truncate(v.len().saturating_sub(1));
        v
    }
}

/// Swift `Sequence` algorithms (`map`, `forEach`, `reduce`, `sorted`, `min`, `first`, …) on every
/// receiver: arrays, iterators and ranges, Sets, Dictionaries, Strings and the program's own
/// sequences, through [`SwiftElements`].
pub trait SwiftSequence<K>: SwiftElements<K> {
    seq_core!();
}
impl<K, S: SwiftElements<K> + ?Sized> SwiftSequence<K> for S {}

/// Element-equality searches and Array-returning slicing algorithms (`contains`, `filter`,
/// `prefix`, `dropFirst`, `reversed`, `last`, …) on arrays, iterators and the program's own
/// sequences ([`kind::ArrayLike`]).
pub trait SwiftArrayLike<K>: SwiftElements<K> {
    seq_search!();
    seq_array_like!();
}
impl<K: kind::ArrayLike, S: SwiftElements<K> + ?Sized> SwiftArrayLike<K> for S {}

impl<T: Clone> SwiftElements<kind::Slice> for [T] {
    type Element = T;
    fn ts_elems(&self) -> impl Iterator<Item = T> + '_ {
        self.iter().cloned()
    }
    fn ts_last_element(&self) -> Option<T> {
        self.last().cloned()
    }
    fn ts_all_but_last(&self) -> Vec<T> {
        self[..self.len().saturating_sub(1)].to_vec()
    }
}

/// Every cloneable Rust iterator is a sequence of its remaining elements. This covers Swift
/// ranges (`0..<n` → `Range<i64>`, `1...n` → `RangeInclusive<i64>`) and Rust iterators like
/// `xs.iter()` or `s.chars()`. The receiver is `&self`: the iterator is cloned, so a range stays
/// usable after `r.map { … }`.
impl<I: Iterator + Clone> SwiftElements<kind::Iter> for I {
    type Element = I::Item;
    fn ts_elems(&self) -> impl Iterator<Item = I::Item> + '_ {
        self.clone()
    }
}

/// `count` and `isEmpty` on a cloneable iterator (a range: O(1)).
pub trait SwiftIteratorSequence: SwiftElements<kind::Iter> {
    /// Swift `count` (renamed: collides with `Iterator::count`). O(1) for ranges.
    fn ts_count(&self) -> i64 {
        let it = self.ts_elems();
        match it.size_hint() {
            (lo, Some(hi)) if lo == hi => lo as i64,
            _ => it.count() as i64,
        }
    }
    /// Swift `isEmpty`.
    fn isEmpty(&self) -> bool {
        self.ts_elems().next().is_none()
    }
}
impl<I: Iterator + Clone> SwiftIteratorSequence for I {}

/// A sequence type of the program (`struct Countdown: Sequence`): the compiler implements this
/// marker with `SwiftElements<kind::Custom>`, so the runtime can add the algorithms that arrays
/// get from other traits (`joined(separator:)`) without overlapping them (#359).
pub trait UserSequence: SwiftElements<kind::Custom> {}

/// Swift `Range`/`ClosedRange` bounds: `r.lowerBound`, `r.upperBound` (properties are
/// zero-argument methods). The partial ranges have only the bound they store.
pub trait SwiftRangeLower<T> {
    /// Swift `lowerBound`.
    fn lowerBound(&self) -> T;
}
/// See [`SwiftRangeLower`].
pub trait SwiftRangeUpper<T> {
    /// Swift `upperBound`.
    fn upperBound(&self) -> T;
}
impl<T: Clone> SwiftRangeLower<T> for std::ops::Range<T> {
    fn lowerBound(&self) -> T {
        self.start.clone()
    }
}
impl<T: Clone> SwiftRangeUpper<T> for std::ops::Range<T> {
    fn upperBound(&self) -> T {
        self.end.clone()
    }
}
impl<T: Clone> SwiftRangeLower<T> for std::ops::RangeInclusive<T> {
    fn lowerBound(&self) -> T {
        self.start().clone()
    }
}
impl<T: Clone> SwiftRangeUpper<T> for std::ops::RangeInclusive<T> {
    fn upperBound(&self) -> T {
        self.end().clone()
    }
}
impl<T: Clone> SwiftRangeLower<T> for std::ops::RangeFrom<T> {
    fn lowerBound(&self) -> T {
        self.start.clone()
    }
}
impl<T: Clone> SwiftRangeUpper<T> for std::ops::RangeTo<T> {
    fn upperBound(&self) -> T {
        self.end.clone()
    }
}
impl<T: Clone> SwiftRangeUpper<T> for std::ops::RangeToInclusive<T> {
    fn upperBound(&self) -> T {
        self.end.clone()
    }
}

/// Swift `Range.contains(_:)` / `ClosedRange.contains(_:)`: a comparison with the bounds, so the
/// bound type only needs to be `Comparable` (no iteration).
pub fn ts_range_contains<T: PartialOrd, R: std::ops::RangeBounds<T>>(r: &R, x: &T) -> bool {
    r.contains(x)
}

/// Swift `Range.isEmpty` / `ClosedRange.isEmpty`: a comparison of the bounds, so the bound type
/// only needs to be `Comparable` (no iteration).
#[inline]
pub fn ts_range_is_empty<R: RangeIsEmpty>(r: &R) -> bool {
    r.ts_range_is_empty()
}

/// See [`ts_range_is_empty`].
pub trait RangeIsEmpty {
    /// Does the range hold no value?
    fn ts_range_is_empty(&self) -> bool;
}
impl<T: PartialOrd> RangeIsEmpty for std::ops::Range<T> {
    #[inline]
    fn ts_range_is_empty(&self) -> bool {
        self.is_empty()
    }
}
impl<T: PartialOrd> RangeIsEmpty for std::ops::RangeInclusive<T> {
    #[inline]
    fn ts_range_is_empty(&self) -> bool {
        self.is_empty()
    }
}

/// Swift `clamped(to:)` on `Range` and `ClosedRange`.
pub trait SwiftRangeClamp: Sized {
    /// Swift `clamped(to:)`: this range limited to `limits` (a range of the same kind).
    fn clamped__to(&self, limits: Self) -> Self;
}

/// Swift `overlaps(_:)` on `Range` and `ClosedRange`, with either kind as the argument.
pub trait SwiftRangeOverlaps<R> {
    /// Swift `overlaps(_:)`: do the two ranges share an element?
    fn overlaps(&self, other: R) -> bool;
}

/// `x` moved into `lo...hi`, as Swift's `clamped(to:)` computes each bound.
fn clamp_bound<T: PartialOrd + Clone>(x: &T, lo: &T, hi: &T) -> T {
    if lo > x {
        lo.clone()
    } else if hi < x {
        hi.clone()
    } else {
        x.clone()
    }
}

impl<T: PartialOrd + Clone> SwiftRangeClamp for std::ops::Range<T> {
    fn clamped__to(&self, l: Self) -> Self {
        clamp_bound(&self.start, &l.start, &l.end)..clamp_bound(&self.end, &l.start, &l.end)
    }
}
impl<T: PartialOrd + Clone> SwiftRangeClamp for std::ops::RangeInclusive<T> {
    fn clamped__to(&self, l: Self) -> Self {
        let (lo, hi) = (l.start(), l.end());
        clamp_bound(self.start(), lo, hi)..=clamp_bound(self.end(), lo, hi)
    }
}
impl<T: PartialOrd> SwiftRangeOverlaps<std::ops::Range<T>> for std::ops::Range<T> {
    fn overlaps(&self, o: std::ops::Range<T>) -> bool {
        !(o.end <= self.start || self.end <= o.start || self.start >= self.end || o.start >= o.end)
    }
}
impl<T: PartialOrd> SwiftRangeOverlaps<std::ops::RangeInclusive<T>> for std::ops::Range<T> {
    fn overlaps(&self, o: std::ops::RangeInclusive<T>) -> bool {
        !(o.end() < &self.start || &self.end <= o.start() || self.start >= self.end)
    }
}
impl<T: PartialOrd> SwiftRangeOverlaps<std::ops::RangeInclusive<T>> for std::ops::RangeInclusive<T> {
    fn overlaps(&self, o: std::ops::RangeInclusive<T>) -> bool {
        !(o.end() < self.start() || self.end() < o.start())
    }
}
impl<T: PartialOrd> SwiftRangeOverlaps<std::ops::Range<T>> for std::ops::RangeInclusive<T> {
    fn overlaps(&self, o: std::ops::Range<T>) -> bool {
        !(self.end() < &o.start || &o.end <= self.start() || o.start >= o.end)
    }
}

/// Swift's `~=` for a range pattern (`(1...5) ~= x`) and for a value (`a ~= b` is `a == b`):
/// `::rustyswift_rt::ts_pattern_match(&pattern, &value)`.
pub trait SwiftPatternMatch<V: ?Sized> {
    /// Does `value` match this pattern?
    fn ts_pattern_match(&self, value: &V) -> bool;
}
impl<T: PartialOrd> SwiftPatternMatch<T> for std::ops::Range<T> {
    fn ts_pattern_match(&self, v: &T) -> bool {
        &self.start <= v && v < &self.end
    }
}
impl<T: PartialOrd> SwiftPatternMatch<T> for std::ops::RangeInclusive<T> {
    fn ts_pattern_match(&self, v: &T) -> bool {
        self.start() <= v && v <= self.end()
    }
}
impl<T: PartialOrd> SwiftPatternMatch<T> for std::ops::RangeFrom<T> {
    fn ts_pattern_match(&self, v: &T) -> bool {
        &self.start <= v
    }
}
impl<T: PartialOrd> SwiftPatternMatch<T> for std::ops::RangeTo<T> {
    fn ts_pattern_match(&self, v: &T) -> bool {
        v < &self.end
    }
}
impl<T: PartialOrd> SwiftPatternMatch<T> for std::ops::RangeToInclusive<T> {
    fn ts_pattern_match(&self, v: &T) -> bool {
        v <= &self.end
    }
}
/// `pattern ~= value`.
pub fn ts_pattern_match<P: SwiftPatternMatch<V> + ?Sized, V: ?Sized>(pattern: &P, value: &V) -> bool {
    pattern.ts_pattern_match(value)
}

/// Swift `Sequence` (and `Collection`) as a generic constraint: `func f<S: Sequence>(_ s: S)
/// where S.Element: P` is `fn f<S: Sequence>(s: S) where S::Element: P`, and `for x in s` iterates
/// it. Every Rust `IntoIterator` is one, with its `Item` as the `Element` (#120).
///
/// `Element` is `Clone + 'static`, like a generic parameter (Swift elements are copyable values
/// that never borrow), so generic code can copy one out (`xs[i]` on `[S.Element]`, #305).
pub trait Sequence: IntoIterator<Item = <Self as Sequence>::Element> {
    /// Swift `Element`.
    type Element: Clone + 'static;
}
impl<I: IntoIterator> Sequence for I
where
    I::Item: Clone + 'static,
{
    type Element = I::Item;
}

/// Swift `IteratorProtocol` as a generic constraint: `struct Steps<I: IteratorProtocol>` is
/// `struct Steps<I: ::rustyswift_rt::IteratorProtocol>`, and `it.next()` steps it. Every Rust
/// `Iterator` is one, with its `Item` as the `Element` (#359).
pub trait IteratorProtocol: Iterator<Item = <Self as IteratorProtocol>::Element> {
    /// Swift `Element`.
    type Element: Clone + 'static;
}
impl<I: Iterator> IteratorProtocol for I
where
    I::Item: Clone + 'static,
{
    type Element = I::Item;
}

/// `borrow xs` passed for a generic `S: Sequence` (or `some Sequence<Element>`) parameter: the
/// elements of `xs`, read through the borrow and copied one at a time, so `xs` is neither moved
/// nor copied as a whole and the parameter's `Element` is `xs`'s (`T`, not `&T`). A `Set`'s
/// `union(borrow other)` iterates `other` in place (docs/design/proposals/stdlib-in-rustyswift.md
/// §5.2).
#[inline]
pub fn ts_borrowed_seq<'a, C: ?Sized>(c: &'a C) -> impl Iterator<Item = <<&'a C as IntoIterator>::Item as OwnedItem>::Owned> + Clone + 'a
where
    &'a C: IntoIterator<IntoIter: Clone>,
    <&'a C as IntoIterator>::Item: OwnedItem,
{
    c.into_iter().map(OwnedItem::ts_owned)
}

/// A sequence parameter whose element is fixed (`S: Sequence where S.Element == T`, or
/// `some Sequence<T>`): any copyable `IntoIterator` of `T`s or of `&T`s, so `xs`, `[1, 2]`, a
/// range and `borrow xs` are all accepted (docs/design/proposals/stdlib-in-rustyswift.md §5.2).
/// The function body sees it through [`SeqOf`], a sequence of `T`s.
pub trait SequenceOf<T>: IntoIterator<Item: ElementOf<T>> + Clone {}
impl<T, S: IntoIterator<Item: ElementOf<T>> + Clone> SequenceOf<T> for S {}

/// An element of a [`SequenceOf<T>`]: a `T` (moved) or a `&T` (copied).
pub trait ElementOf<T> {
    /// The element as a `T`.
    fn ts_into_element(self) -> T;
    /// The element, read in place: `for x in borrow s` over a sequence parameter binds `x` to
    /// this, so an element is copied only where the loop body keeps it ([`SeqOf::ts_items`]).
    fn ts_element(&self) -> &T;
}
impl<T> ElementOf<T> for T {
    #[inline(always)]
    fn ts_into_element(self) -> T {
        self
    }
    #[inline(always)]
    fn ts_element(&self) -> &T {
        self
    }
}
impl<T: Clone> ElementOf<T> for &T {
    #[inline(always)]
    fn ts_into_element(self) -> T {
        self.clone()
    }
    #[inline(always)]
    fn ts_element(&self) -> &T {
        self
    }
}

/// A [`SequenceOf<T>`] parameter as the function body sees it: a sequence of `T`s.
pub struct SeqOf<S, T>(S, std::marker::PhantomData<fn() -> T>);
impl<S: SequenceOf<T>, T> SeqOf<S, T> {
    /// `let xs = SeqOf::<_, T>::new(xs)` at the start of the function.
    #[inline(always)]
    pub fn new(s: S) -> Self {
        SeqOf(s, std::marker::PhantomData)
    }
    /// `for x in borrow s`: the sequence's own items, `T`s or `&T`s, each read in place through
    /// [`ElementOf::ts_element`] (`let x = ElementOf::<T>::ts_element(&item);`). A `borrow xs`
    /// argument's elements are then never copied as they are read, only where the body keeps one
    /// (docs/design/proposals/stdlib-in-rustyswift.md §5.2).
    #[inline(always)]
    pub fn ts_items(self) -> S::IntoIter {
        self.0.into_iter()
    }
}
impl<S: Clone, T> Clone for SeqOf<S, T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        SeqOf(self.0.clone(), std::marker::PhantomData)
    }
}
impl<S: SequenceOf<T>, T> IntoIterator for SeqOf<S, T> {
    type Item = T;
    type IntoIter = SeqOfIter<S::IntoIter, T>;
    #[inline(always)]
    fn into_iter(self) -> Self::IntoIter {
        SeqOfIter(self.0.into_iter(), std::marker::PhantomData)
    }
}

/// The iterator of a [`SeqOf`].
pub struct SeqOfIter<I, T>(I, std::marker::PhantomData<fn() -> T>);
impl<I: Clone, T> Clone for SeqOfIter<I, T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        SeqOfIter(self.0.clone(), std::marker::PhantomData)
    }
}
impl<I: Iterator<Item: ElementOf<T>>, T> Iterator for SeqOfIter<I, T> {
    type Item = T;
    #[inline(always)]
    fn next(&mut self) -> Option<T> {
        self.0.next().map(ElementOf::ts_into_element)
    }
    #[inline(always)]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
    // the inner iterator's own `fold` (a `HashSet`'s walks its table group by group), for
    // `collect`, `extend` and `for_each`
    #[inline(always)]
    fn fold<B, F: FnMut(B, T) -> B>(self, init: B, mut f: F) -> B {
        self.0.fold(init, move |acc, x| f(acc, x.ts_into_element()))
    }
}
impl<I: DoubleEndedIterator<Item: ElementOf<T>>, T> DoubleEndedIterator for SeqOfIter<I, T> {
    #[inline(always)]
    fn next_back(&mut self) -> Option<T> {
        self.0.next_back().map(ElementOf::ts_into_element)
    }
}
impl<I: ExactSizeIterator<Item: ElementOf<T>>, T> ExactSizeIterator for SeqOfIter<I, T> {}

/// An element read through a borrow (`&T`, or a dictionary's `(&K, &V)`), and its copy.
pub trait OwnedItem {
    /// The element's own type.
    type Owned;
    /// A copy of the element.
    fn ts_owned(self) -> Self::Owned;
}
impl<T: Clone> OwnedItem for &T {
    type Owned = T;
    #[inline]
    fn ts_owned(self) -> T {
        self.clone()
    }
}
impl<K: Clone, V: Clone> OwnedItem for (&K, &V) {
    type Owned = (K, V);
    #[inline]
    fn ts_owned(self) -> (K, V) {
        (self.0.clone(), self.1.clone())
    }
}

/// `Array(s)` for a generic `S: Sequence`: the elements of a copy of `s`, in order (Swift does
/// not consume `s`).
pub fn ts_sequence_array<S: Sequence + Clone>(s: &S) -> Vec<S::Element> {
    s.clone().into_iter().collect()
}

/// Swift `AnyIterator<Element>`: any iterator, behind one type. `AnyIterator(base)` wraps an
/// iterator and `AnyIterator { … }` calls the closure for each element. Copies share the
/// iteration state (Swift's `AnyIterator` is a reference to its base).
pub struct AnyIterator<T>(std::rc::Rc<std::cell::RefCell<Box<dyn Iterator<Item = T>>>>);

impl<T: 'static> AnyIterator<T> {
    /// Swift `AnyIterator(_ base:)`.
    pub fn new<I: Iterator<Item = T> + 'static>(base: I) -> Self {
        AnyIterator(std::rc::Rc::new(std::cell::RefCell::new(Box::new(base))))
    }
    /// Swift `AnyIterator(_ body: @escaping () -> Element?)`.
    pub fn from_fn<F: FnMut() -> Option<T> + 'static>(body: F) -> Self {
        Self::new(std::iter::from_fn(body))
    }
    /// Swift `next()`, which does not need a `var` (the state is shared).
    #[allow(clippy::should_implement_trait)]
    pub fn next(&self) -> Option<T> {
        self.0.borrow_mut().next()
    }
}
impl<T> Clone for AnyIterator<T> {
    fn clone(&self) -> Self {
        AnyIterator(self.0.clone())
    }
}
impl<T> Iterator for AnyIterator<T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        self.0.borrow_mut().next()
    }
}
impl<T> std::fmt::Debug for AnyIterator<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AnyIterator<_>")
    }
}
impl<T> ToSwiftArray for AnyIterator<T> {
    type Element = T;
    fn ts_to_array(&self) -> Vec<T> {
        self.clone().collect()
    }
}

/// Swift `AnySequence<Element>`: any sequence, behind one type. `AnySequence(base)` wraps a
/// sequence (a copy of it is iterated each time) and `AnySequence { … }` calls the closure for a
/// fresh iterator each time.
pub struct AnySequence<T>(std::rc::Rc<dyn Fn() -> AnyIterator<T>>);

impl<T: 'static> AnySequence<T> {
    /// Swift `AnySequence(_ base:)`.
    pub fn new<S: IntoIterator<Item = T> + Clone + 'static>(base: S) -> Self {
        AnySequence(std::rc::Rc::new(move || AnyIterator::new(base.clone().into_iter())))
    }
    /// Swift `AnySequence(_ makeUnderlyingIterator: @escaping () -> Iterator)`.
    pub fn from_fn<I: Iterator<Item = T> + 'static, F: Fn() -> I + 'static>(make: F) -> Self {
        AnySequence(std::rc::Rc::new(move || AnyIterator::new(make())))
    }
    /// Swift `makeIterator()`.
    pub fn makeIterator(&self) -> AnyIterator<T> {
        (self.0)()
    }
}
impl<T> Clone for AnySequence<T> {
    fn clone(&self) -> Self {
        AnySequence(self.0.clone())
    }
}
impl<T> IntoIterator for AnySequence<T> {
    type Item = T;
    type IntoIter = AnyIterator<T>;
    fn into_iter(self) -> AnyIterator<T> {
        (self.0)()
    }
}
impl<T> IntoIterator for &AnySequence<T> {
    type Item = T;
    type IntoIter = AnyIterator<T>;
    fn into_iter(self) -> AnyIterator<T> {
        (self.0)()
    }
}
impl<T> std::fmt::Debug for AnySequence<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AnySequence<_>")
    }
}
impl<T> ToSwiftArray for AnySequence<T> {
    type Element = T;
    fn ts_to_array(&self) -> Vec<T> {
        (self.0)().collect()
    }
}
impl<T> SwiftElements<kind::Custom> for AnySequence<T> {
    type Element = T;
    fn ts_elems(&self) -> impl Iterator<Item = T> + '_ {
        (self.0)()
    }
}

/// A class of the program that is a sequence (#359): the compiler implements this for the
/// class's storage `C`. `this` is the object, so a class that is its own iterator can hand out
/// itself ([`ClassIter`]).
pub trait SwiftClassSequence {
    /// The iterator `makeIterator()` returns.
    type Iter: Iterator;
    /// Swift `makeIterator()` on the object.
    fn ts_class_iter(this: &std::rc::Rc<Self>) -> Self::Iter;
}

/// A class of the program that is an iterator: its `next()` takes `&self` (a class's state is
/// shared), so [`ClassIter`] can call it through the object.
pub trait SwiftClassIterator {
    /// Swift `Element`.
    type Element;
    /// Swift `next()`.
    fn ts_next(&self) -> Option<Self::Element>;
}

/// A class object that is a sequence, as a Rust `IntoIterator` (which `Rc<C>` cannot be, by the
/// orphan rule). The compiler wraps a class object passed where a sequence is needed: an
/// `S: Sequence` argument, `zip`, `.lazy`, `AnySequence(object)`. A copy is another reference.
pub struct ClassSeq<C: ?Sized>(pub std::rc::Rc<C>);

impl<C: ?Sized> Clone for ClassSeq<C> {
    fn clone(&self) -> Self {
        ClassSeq(self.0.clone())
    }
}
impl<C: SwiftClassSequence + ?Sized> IntoIterator for ClassSeq<C> {
    type Item = <C::Iter as Iterator>::Item;
    type IntoIter = C::Iter;
    fn into_iter(self) -> C::Iter {
        C::ts_class_iter(&self.0)
    }
}
impl<C: SwiftClassSequence + ?Sized> IntoIterator for &ClassSeq<C> {
    type Item = <C::Iter as Iterator>::Item;
    type IntoIter = C::Iter;
    fn into_iter(self) -> C::Iter {
        C::ts_class_iter(&self.0)
    }
}
/// A field typed `S: Sequence` that holds a class's object reads as the object.
impl<C: ?Sized> std::ops::Deref for ClassSeq<C> {
    type Target = std::rc::Rc<C>;
    fn deref(&self) -> &std::rc::Rc<C> {
        &self.0
    }
}
impl<C: ToSwiftArray + ?Sized> ToSwiftArray for ClassSeq<C> {
    type Element = C::Element;
    fn ts_to_array(&self) -> Vec<C::Element> {
        self.0.ts_to_array()
    }
}
impl<C: ?Sized> std::fmt::Debug for ClassSeq<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClassSeq<_>")
    }
}

/// A class object that is an iterator, as a Rust `Iterator`: each step calls the object's
/// `next()`, so copies share the iteration, as in Swift. A class that is its own iterator iterates
/// through one of these, and the compiler wraps a class iterator passed to `AnyIterator(_:)`.
pub struct ClassIter<C: ?Sized>(pub std::rc::Rc<C>);

impl<C: ?Sized> Clone for ClassIter<C> {
    fn clone(&self) -> Self {
        ClassIter(self.0.clone())
    }
}
impl<C: SwiftClassIterator + ?Sized> Iterator for ClassIter<C> {
    type Item = C::Element;
    fn next(&mut self) -> Option<C::Element> {
        self.0.ts_next()
    }
}
impl<C: ?Sized> std::ops::Deref for ClassIter<C> {
    type Target = std::rc::Rc<C>;
    fn deref(&self) -> &std::rc::Rc<C> {
        &self.0
    }
}
impl<C: ?Sized> std::fmt::Debug for ClassIter<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClassIter<_>")
    }
}

/// Swift `Sequence` as an `extension Sequence` body sees `self` (#372): elements by value, read
/// from `&self` without consuming or copying the sequence. The compiler implements the
/// extension's trait for every `__S: SequenceView`, so its members reach Arrays, Strings,
/// ranges, Sets, Dictionaries, `AnySequence`/`AnyIterator`, lazy sequences, class sequences and
/// the program's own sequences alike, and generic code over them.
///
/// Not in the prelude: concrete receivers keep the faster prelude traits; this one is named by
/// path or reached through a bound.
pub trait SequenceView {
    /// Swift `Element`.
    type Element: Clone + 'static;
    /// The elements, in order, by value.
    fn ts_elems(&self) -> impl Iterator<Item = Self::Element> + '_;
    /// The first element (see [`SwiftElements::ts_first_element`]).
    fn ts_first_element(&self) -> Option<Self::Element> {
        self.ts_elems().next()
    }
    /// The last element.
    fn ts_last_element(&self) -> Option<Self::Element> {
        self.ts_elems().last()
    }
    /// Every element but the last.
    fn ts_all_but_last(&self) -> Vec<Self::Element> {
        let mut v: Vec<_> = self.ts_elems().collect();
        v.truncate(v.len().saturating_sub(1));
        v
    }
    /// Swift `underestimatedCount` (`0` unless the sequence knows its length).
    fn underestimatedCount(&self) -> i64 {
        self.ts_elems().size_hint().0 as i64
    }
    /// `Array(self)`.
    fn ts_to_array(&self) -> Vec<Self::Element> {
        self.ts_elems().collect()
    }
    /// Swift `lazy`: reads the elements of `self` when they are needed.
    fn lazy(&self) -> crate::lazy::Lazy<impl Iterator<Item = Self::Element> + '_> {
        crate::lazy::Lazy::new(self.ts_elems())
    }
    /// Swift `joined()` on a sequence of strings.
    fn joined(&self) -> String
    where
        Self::Element: crate::string::StrPiece,
    {
        let mut out = String::new();
        for s in self.ts_elems() {
            crate::string::StrPiece::with_str(&s, |s| out.push_str(s));
        }
        out
    }
    /// Swift `joined(separator:)` on a sequence of strings.
    fn joined__separator<P: crate::string::StrPiece>(&self, sep: P) -> String
    where
        Self::Element: crate::string::StrPiece,
    {
        sep.with_str(|sep| {
            let mut out = String::new();
            for (i, s) in self.ts_elems().enumerate() {
                if i > 0 {
                    out.push_str(sep);
                }
                crate::string::StrPiece::with_str(&s, |s| out.push_str(s));
            }
            out
        })
    }
}

/// Every collection is a sequence (Arrays, `ArraySlice`, Strings, ranges of integers, Sets,
/// Dictionaries, the program's own collections, and references to them).
impl<C: crate::collection::Collection + ?Sized> SequenceView for C {
    type Element = C::Element;
    fn ts_elems(&self) -> impl Iterator<Item = C::Element> + '_ {
        crate::collection::Collection::ts_elems(self)
    }
}
impl<T: Clone + 'static> SequenceView for AnySequence<T> {
    type Element = T;
    fn ts_elems(&self) -> impl Iterator<Item = T> + '_ {
        (self.0)()
    }
}
/// The remaining elements, read through the shared iteration state (as Swift's `AnyIterator`).
impl<T: Clone + 'static> SequenceView for AnyIterator<T> {
    type Element = T;
    fn ts_elems(&self) -> impl Iterator<Item = T> + '_ {
        std::iter::from_fn(move || self.next())
    }
}
impl<T> SequenceView for std::ops::RangeFrom<T>
where
    std::ops::RangeFrom<T>: Iterator<Item = T> + Clone,
    T: Clone + 'static,
{
    type Element = T;
    fn ts_elems(&self) -> impl Iterator<Item = T> + '_ {
        self.clone()
    }
}
impl<C: SwiftClassSequence + ?Sized> SequenceView for ClassSeq<C>
where
    <C::Iter as Iterator>::Item: Clone + 'static,
{
    type Element = <C::Iter as Iterator>::Item;
    fn ts_elems(&self) -> impl Iterator<Item = Self::Element> + '_ {
        C::ts_class_iter(&self.0)
    }
}

/// A value of a generic `S: Sequence` (any cloneable `IntoIterator`), borrowed as a
/// [`SequenceView`], so generic code can call the program's `extension Sequence` members on it:
/// `s.total()` is `SeqRef(&s).total()`. Each read iterates a copy of `s` (#372).
pub struct SeqRef<'a, S: ?Sized>(pub &'a S);

impl<S: IntoIterator + Clone> SequenceView for SeqRef<'_, S>
where
    S::Item: Clone + 'static,
{
    type Element = S::Item;
    fn ts_elems(&self) -> impl Iterator<Item = S::Item> + '_ {
        self.0.clone().into_iter()
    }
}

/// The Sequence algorithms on a value of a generic `S: Sequence`: `s.map(f)` is
/// `SeqRef(&s).ts_map(f)`, through [`SwiftSequence`] like every other receiver (#470).
impl<S: IntoIterator + Clone> SwiftElements<kind::View> for SeqRef<'_, S> {
    type Element = S::Item;
    fn ts_elems(&self) -> impl Iterator<Item = S::Item> + '_ {
        self.0.clone().into_iter()
    }
}

/// `self` in an `extension Sequence` (a `__S: SequenceView`), as a receiver of the Sequence
/// algorithms: `map(f)` in such a member is `ViewRef(self).ts_map(f)` (#470).
pub struct ViewRef<'a, S: ?Sized>(pub &'a S);

impl<S: SequenceView + ?Sized> SwiftElements<kind::View> for ViewRef<'_, S> {
    type Element = S::Element;
    #[inline]
    fn ts_elems(&self) -> impl Iterator<Item = S::Element> + '_ {
        self.0.ts_elems()
    }
    #[inline]
    fn ts_first_element(&self) -> Option<S::Element> {
        self.0.ts_first_element()
    }
    #[inline]
    fn ts_last_element(&self) -> Option<S::Element> {
        self.0.ts_last_element()
    }
    #[inline]
    fn ts_all_but_last(&self) -> Vec<S::Element> {
        self.0.ts_all_but_last()
    }
}

/// A `String` passed where a sequence is needed: an `S: Sequence` argument, `some Sequence`, a
/// field typed `S: Sequence` (#384). A `String` cannot be a Rust `IntoIterator` (orphan rule),
/// so the compiler wraps it; it iterates its `Character`s, as Swift's `String` does, and reads as
/// the String everywhere else (`Deref`, printing, comparing).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct StrSeq(pub String);

impl IntoIterator for StrSeq {
    type Item = crate::Character;
    type IntoIter = crate::string::IntoCharacters;
    fn into_iter(self) -> Self::IntoIter {
        crate::string::IntoCharacters::new(self.0)
    }
}
impl<'a> IntoIterator for &'a StrSeq {
    type Item = crate::Character;
    type IntoIter = crate::string::Characters<'a>;
    fn into_iter(self) -> Self::IntoIter {
        crate::string::Characters::new(&self.0)
    }
}
impl std::ops::Deref for StrSeq {
    type Target = String;
    fn deref(&self) -> &String {
        &self.0
    }
}
impl std::fmt::Debug for StrSeq {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.0, f)
    }
}
impl std::fmt::Display for StrSeq {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl ToSwiftArray for StrSeq {
    type Element = crate::Character;
    fn ts_to_array(&self) -> Vec<crate::Character> {
        crate::string::Characters::new(&self.0).collect()
    }
}
impl SequenceView for StrSeq {
    type Element = crate::Character;
    fn ts_elems(&self) -> impl Iterator<Item = crate::Character> + '_ {
        crate::string::Characters::new(&self.0)
    }
}
impl crate::describe::SwiftDescription for StrSeq {
    fn description(&self) -> String {
        self.0.clone()
    }
    fn debugDescription(&self) -> String {
        crate::describe::SwiftDescription::debugDescription(&self.0)
    }
    fn ts_type_name(n: &mut crate::describe::TypeName) {
        n.std("String")
    }
}

/// What the compiler wraps as a [`StrSeq`]: a `String`, or a value that already is one (a field
/// of a generic type that the type environment sees as `String`).
pub trait IntoStrSeq {
    /// The wrapped value.
    fn ts_into_str_seq(self) -> StrSeq;
}
impl IntoStrSeq for String {
    fn ts_into_str_seq(self) -> StrSeq {
        StrSeq(self)
    }
}
impl IntoStrSeq for StrSeq {
    fn ts_into_str_seq(self) -> StrSeq {
        self
    }
}
/// `ts_str_seq(s)`: a `String` where a sequence is needed (#384).
pub fn ts_str_seq<T: IntoStrSeq>(v: T) -> StrSeq {
    v.ts_into_str_seq()
}

/// What an `extension Sequence` member that returns `Self` copies `self` with (#384): a clone,
/// or, for a lazy sequence (whose closures cannot be cloned), the sequence itself, read once.
pub trait SeqCopy {
    /// Swift's copy of `self`.
    fn ts_seq_copy(&self) -> Self;
}
impl<T: Clone> SeqCopy for T {
    fn ts_seq_copy(&self) -> Self {
        self.clone()
    }
}
