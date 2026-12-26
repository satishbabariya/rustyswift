//! Swift `ArraySlice<T>`: a copy of a contiguous run of an Array's elements that keeps the
//! Array's indices (issue #103).
//!
//! `xs[2...]`, `xs.dropFirst(2)` and `xs.suffix(3)` are slices. In Swift a slice shares its
//! base's indices: `xs[2...].startIndex == 2`, `xs[2...][3]` is `xs[3]`, and
//! `xs[2...].firstIndex(of: v)` is an index valid in `xs`. An `ArraySlice` here owns its
//! elements (values move, nothing is shared with the base) and remembers the index of its
//! first element, `start`.
//!
//! It dereferences to `Vec<T>`, so every Array method that does not deal in indices
//! (`count`, `map`, `filter`, `contains`, `first`, `sorted`, `append`, …) works unchanged
//! through autoderef. The index-based API is implemented here and takes precedence:
//! subscripts (`ts_at`/`ts_get`/`ts_set` with an absolute index or range), `startIndex`,
//! `endIndex`, `indices`, `firstIndex`/`lastIndex`, `index(after:)`/`index(before:)`,
//! `insert(_:at:)`, `remove(at:)`, `swapAt`, and `removeFirst`/`popFirst`, which advance
//! `startIndex` as Swift's do.

use std::borrow::Borrow;
use std::hash::{Hash, Hasher};
use std::ops::{Deref, DerefMut, Range, RangeFrom, RangeFull, RangeInclusive, RangeTo, RangeToInclusive};

use crate::describe::{SwiftDescription, TypeName};
use crate::subscript::{MutableSubscript, Subscript, SubscriptGet, SubscriptSet};
use crate::util;

/// Swift `ArraySlice<Element>`.
#[derive(Clone, Debug, Default)]
pub struct ArraySlice<T> {
    start: i64,
    elems: Vec<T>,
}

impl<T> ArraySlice<T> {
    /// A slice whose first element has index `start`.
    pub fn ts_new(start: i64, elems: Vec<T>) -> Self {
        ArraySlice { start, elems }
    }
    /// The elements, as an Array (indices restart at 0).
    pub fn ts_into_vec(self) -> Vec<T> {
        self.elems
    }
    fn end(&self) -> i64 {
        self.start + util::int(self.elems.len())
    }
    /// A Swift index of this slice → a `usize` offset into `elems` (traps like Swift).
    #[track_caller]
    fn offset(&self, i: i64) -> usize {
        if i < self.start {
            panic!("Fatal error: Index out of range");
        }
        util::index(i - self.start, self.elems.len())
    }
    /// A range of Swift indices of this slice → a `usize` range into `elems`.
    #[track_caller]
    fn offsets(&self, lo: Option<i64>, hi: Option<i64>) -> Range<usize> {
        let (lo, hi) = (lo.unwrap_or(self.start), hi.unwrap_or(self.end()));
        if lo < self.start || hi < lo || hi > self.end() {
            panic!("Fatal error: Range out of bounds");
        }
        (lo - self.start) as usize..(hi - self.start) as usize
    }

    /// Swift `startIndex`.
    pub fn startIndex(&self) -> i64 {
        self.start
    }
    /// Swift `endIndex`.
    pub fn endIndex(&self) -> i64 {
        self.end()
    }
    /// Swift `indices`.
    pub fn indices(&self) -> Range<i64> {
        self.start..self.end()
    }
    /// Swift `index(after:)`.
    pub fn index__after(&self, i: i64) -> i64 {
        i + 1
    }
    /// Swift `index(before:)`.
    pub fn index__before(&self, i: i64) -> i64 {
        i - 1
    }
    /// Swift `firstIndex(of:)`: an index of the base Array.
    pub fn firstIndex__of<Q: Borrow<T>>(&self, x: Q) -> Option<i64>
    where
        T: PartialEq,
    {
        let x = x.borrow();
        self.elems.iter().position(|e| e == x).map(|i| self.start + util::int(i))
    }
    /// Swift `firstIndex(where:)`.
    pub fn firstIndex__where<F: FnMut(T) -> bool>(&self, mut f: F) -> Option<i64>
    where
        T: Clone,
    {
        self.elems.iter().position(|e| f(e.clone())).map(|i| self.start + util::int(i))
    }
    /// Swift `lastIndex(of:)`.
    pub fn lastIndex__of<Q: Borrow<T>>(&self, x: Q) -> Option<i64>
    where
        T: PartialEq,
    {
        let x = x.borrow();
        self.elems.iter().rposition(|e| e == x).map(|i| self.start + util::int(i))
    }
    /// Swift `lastIndex(where:)`.
    pub fn lastIndex__where<F: FnMut(T) -> bool>(&self, mut f: F) -> Option<i64>
    where
        T: Clone,
    {
        self.elems.iter().rposition(|e| f(e.clone())).map(|i| self.start + util::int(i))
    }
    /// Swift `insert(_:at:)`, at an index of the slice (`endIndex` appends).
    #[track_caller]
    pub fn insert___at(&mut self, x: T, i: i64) {
        if i < self.start {
            panic!("Fatal error: Array index is out of range");
        }
        let at = util::insertion_index(i - self.start, self.elems.len());
        self.elems.insert(at, x);
    }
    /// Swift `remove(at:)`.
    #[track_caller]
    pub fn remove__at(&mut self, i: i64) -> T {
        let at = self.offset(i);
        self.elems.remove(at)
    }
    /// Swift `swapAt(_:_:)`.
    #[track_caller]
    pub fn swapAt(&mut self, i: i64, j: i64) {
        let (a, b) = (self.offset(i), self.offset(j));
        self.elems.swap(a, b);
    }
    /// Swift `removeFirst()`: the slice's `startIndex` moves up.
    #[track_caller]
    pub fn removeFirst(&mut self) -> T {
        if self.elems.is_empty() {
            panic!("Fatal error: Can't remove first element from an empty collection");
        }
        self.start += 1;
        self.elems.remove(0)
    }
    /// Swift `removeFirst(_:)`.
    #[track_caller]
    pub fn ts_removeFirst_1(&mut self, k: i64) {
        let k = util::count(k, "remove");
        if k > self.elems.len() {
            panic!("Fatal error: Can't remove more items from a collection than it contains");
        }
        self.start += util::int(k);
        self.elems.drain(..k);
    }
    /// Swift `popFirst()`.
    pub fn popFirst(&mut self) -> Option<T> {
        if self.elems.is_empty() {
            return None;
        }
        self.start += 1;
        Some(self.elems.remove(0))
    }
}

impl<T> Deref for ArraySlice<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> {
        &self.elems
    }
}
impl<T> DerefMut for ArraySlice<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        &mut self.elems
    }
}

impl<T> IntoIterator for ArraySlice<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.elems.into_iter()
    }
}
impl<'a, T> IntoIterator for &'a ArraySlice<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.elems.iter()
    }
}
impl<'a, T> IntoIterator for &'a mut ArraySlice<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.elems.iter_mut()
    }
}

// Equality compares the elements only, as Swift's does (`xs[1...] == [2, 3]`).
impl<T: PartialEq> PartialEq for ArraySlice<T> {
    fn eq(&self, other: &Self) -> bool {
        self.elems == other.elems
    }
}
impl<T: Eq> Eq for ArraySlice<T> {}
impl<T: PartialEq> PartialEq<Vec<T>> for ArraySlice<T> {
    fn eq(&self, other: &Vec<T>) -> bool {
        &self.elems == other
    }
}
impl<T: PartialEq> PartialEq<ArraySlice<T>> for Vec<T> {
    fn eq(&self, other: &ArraySlice<T>) -> bool {
        self == &other.elems
    }
}
impl<T: Hash> Hash for ArraySlice<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.elems.hash(state)
    }
}

impl<T: SwiftDescription> SwiftDescription for ArraySlice<T> {
    fn description(&self) -> String {
        self.elems.as_slice().description()
    }
    /// Swift names the type when a slice is an element or a field: `[ArraySlice([1, 2])]`
    fn debugDescription(&self) -> String {
        format!("ArraySlice({})", self.elems.as_slice().description())
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("ArraySlice");
        n.arg::<T>();
    }
}

impl<T> MutableSubscript for ArraySlice<T> {}

impl<T> Subscript<i64> for ArraySlice<T> {
    type Output = T;
    #[track_caller]
    fn ts_at(&self, i: i64) -> &T {
        &self.elems[self.offset(i)]
    }
    #[track_caller]
    fn ts_at_mut(&mut self, i: i64) -> &mut T {
        let at = self.offset(i);
        &mut self.elems[at]
    }
}
impl<T: Clone> SubscriptGet<i64> for ArraySlice<T> {
    type Value = T;
    #[track_caller]
    fn ts_get(&self, i: i64) -> T {
        self.elems[self.offset(i)].clone()
    }
}
impl<T: Clone> SubscriptGet<&i64> for ArraySlice<T> {
    type Value = T;
    #[track_caller]
    fn ts_get(&self, i: &i64) -> T {
        self.elems[self.offset(*i)].clone()
    }
}
impl<T> SubscriptSet<i64, T> for ArraySlice<T> {
    #[track_caller]
    fn ts_set(&mut self, i: i64, v: T) {
        let at = self.offset(i);
        self.elems[at] = v;
    }
}

/// The two ends of a Swift range of indices (`None`: open), the upper one exclusive.
pub trait RangeEnds {
    /// `(lower, exclusive upper)`.
    fn ts_ends(&self) -> (Option<i64>, Option<i64>);
}
impl RangeEnds for Range<i64> {
    fn ts_ends(&self) -> (Option<i64>, Option<i64>) {
        (Some(self.start), Some(self.end))
    }
}
impl RangeEnds for RangeInclusive<i64> {
    #[track_caller]
    fn ts_ends(&self) -> (Option<i64>, Option<i64>) {
        (Some(*self.start()), Some(util::inclusive_end(*self.end())))
    }
}
impl RangeEnds for RangeFrom<i64> {
    fn ts_ends(&self) -> (Option<i64>, Option<i64>) {
        (Some(self.start), None)
    }
}
impl RangeEnds for RangeTo<i64> {
    fn ts_ends(&self) -> (Option<i64>, Option<i64>) {
        (None, Some(self.end))
    }
}
impl RangeEnds for RangeToInclusive<i64> {
    #[track_caller]
    fn ts_ends(&self) -> (Option<i64>, Option<i64>) {
        (None, Some(util::inclusive_end(self.end)))
    }
}
impl RangeEnds for RangeFull {
    fn ts_ends(&self) -> (Option<i64>, Option<i64>) {
        (None, None)
    }
}

macro_rules! slice_of_slice {
    ($($R:ty),*) => {$(
        impl<T> Subscript<$R> for ArraySlice<T> {
            type Output = [T];
            #[track_caller]
            fn ts_at(&self, r: $R) -> &[T] {
                let (lo, hi) = r.ts_ends();
                &self.elems[self.offsets(lo, hi)]
            }
            #[track_caller]
            fn ts_at_mut(&mut self, r: $R) -> &mut [T] {
                let (lo, hi) = r.ts_ends();
                let b = self.offsets(lo, hi);
                &mut self.elems[b]
            }
        }
        impl<T: Clone> SubscriptGet<$R> for ArraySlice<T> {
            type Value = ArraySlice<T>;
            #[track_caller]
            fn ts_get(&self, r: $R) -> ArraySlice<T> {
                let (lo, hi) = r.ts_ends();
                let b = self.offsets(lo, hi);
                ArraySlice { start: self.start + util::int(b.start), elems: self.elems[b].to_vec() }
            }
        }
    )*};
}
slice_of_slice!(Range<i64>, RangeInclusive<i64>, RangeFrom<i64>, RangeTo<i64>, RangeToInclusive<i64>, RangeFull);

/// Swift's slicing methods on an Array and on a slice: `dropFirst`, `dropLast`, `prefix`,
/// `suffix` return an `ArraySlice` that keeps the base's indices. Implemented for `Vec<T>`
/// and `ArraySlice<T>` (not `[T]`), so method resolution finds them before the
/// standard library's `@_arrayLike extension Sequence` methods of `[T]`, which return Arrays.
pub trait SwiftSliceOps {
    /// Swift `Element`.
    type Element;
    /// Swift `dropFirst()`.
    fn dropFirst(&self) -> ArraySlice<Self::Element>;
    /// Swift `dropFirst(_:)`.
    fn ts_dropFirst_1(&self, n: i64) -> ArraySlice<Self::Element>;
    /// Swift `dropLast()`.
    fn dropLast(&self) -> ArraySlice<Self::Element>;
    /// Swift `dropLast(_:)`.
    fn ts_dropLast_1(&self, n: i64) -> ArraySlice<Self::Element>;
    /// Swift `prefix(_:)`.
    fn prefix(&self, n: i64) -> ArraySlice<Self::Element>;
    /// Swift `suffix(_:)`.
    fn suffix(&self, n: i64) -> ArraySlice<Self::Element>;
    /// Swift `prefix(upTo:)`: the elements before index `end`.
    fn prefix__upTo(&self, end: i64) -> ArraySlice<Self::Element>;
    /// Swift `prefix(through:)`: the elements up to and including index `end`.
    fn prefix__through(&self, end: i64) -> ArraySlice<Self::Element>;
    /// Swift `suffix(from:)`: the elements from index `start` on.
    fn suffix__from(&self, start: i64) -> ArraySlice<Self::Element>;
}

/// The offsets of the Swift indices `lo..<hi` of a collection whose indices are
/// `start..<start + len`; traps like Swift when they are out of bounds.
#[track_caller]
fn sub_offsets(start: i64, len: usize, lo: i64, hi: i64) -> Range<usize> {
    if lo < start || hi < lo || hi > start + util::int(len) {
        panic!("Fatal error: Range out of bounds");
    }
    (lo - start) as usize..(hi - start) as usize
}

/// `(start index, elements)` of a slice, for the runtime's `Collection` impl.
pub(crate) fn slice_parts<T>(s: &ArraySlice<T>) -> (i64, &[T]) {
    (s.start, s.elems.as_slice())
}

/// `(start index, elements)` of a collection, for [`SwiftSliceOps`].
trait SliceBase<T> {
    fn ts_base(&self) -> (i64, &[T]);
}
impl<T> SliceBase<T> for Vec<T> {
    fn ts_base(&self) -> (i64, &[T]) {
        (0, self.as_slice())
    }
}
impl<T> SliceBase<T> for ArraySlice<T> {
    fn ts_base(&self) -> (i64, &[T]) {
        (self.start, self.elems.as_slice())
    }
}

macro_rules! slice_ops {
    ($($S:ident),*) => {$(
        impl<T: Clone> SwiftSliceOps for $S<T> {
            type Element = T;
            fn dropFirst(&self) -> ArraySlice<T> {
                self.ts_dropFirst_1(1)
            }
            #[track_caller]
            fn ts_dropFirst_1(&self, n: i64) -> ArraySlice<T> {
                let (start, es) = self.ts_base();
                let k = util::count(n, "drop").min(es.len());
                ArraySlice { start: start + util::int(k), elems: es[k..].to_vec() }
            }
            fn dropLast(&self) -> ArraySlice<T> {
                self.ts_dropLast_1(1)
            }
            #[track_caller]
            fn ts_dropLast_1(&self, n: i64) -> ArraySlice<T> {
                let (start, es) = self.ts_base();
                let k = es.len().saturating_sub(util::count(n, "drop"));
                ArraySlice { start, elems: es[..k].to_vec() }
            }
            #[track_caller]
            fn prefix(&self, n: i64) -> ArraySlice<T> {
                let (start, es) = self.ts_base();
                let k = util::count(n, "take").min(es.len());
                ArraySlice { start, elems: es[..k].to_vec() }
            }
            #[track_caller]
            fn suffix(&self, n: i64) -> ArraySlice<T> {
                let (start, es) = self.ts_base();
                let k = es.len().saturating_sub(util::count(n, "take"));
                ArraySlice { start: start + util::int(k), elems: es[k..].to_vec() }
            }
            #[track_caller]
            fn prefix__upTo(&self, end: i64) -> ArraySlice<T> {
                let (start, es) = self.ts_base();
                ArraySlice { start, elems: es[sub_offsets(start, es.len(), start, end)].to_vec() }
            }
            #[track_caller]
            fn prefix__through(&self, end: i64) -> ArraySlice<T> {
                self.prefix__upTo(end + 1)
            }
            #[track_caller]
            fn suffix__from(&self, from: i64) -> ArraySlice<T> {
                let (start, es) = self.ts_base();
                let end = start + util::int(es.len());
                ArraySlice { start: from, elems: es[sub_offsets(start, es.len(), from, end)].to_vec() }
            }
        }
    )*};
}
slice_ops!(Vec, ArraySlice);

/// `r[i]` of a `Range<Int>`: the index itself, which must lie in the range (Swift's
/// `Range` is its own collection of indices).
impl SubscriptGet<i64> for Range<i64> {
    type Value = i64;
    #[track_caller]
    fn ts_get(&self, i: i64) -> i64 {
        if !self.contains(&i) {
            panic!("Fatal error: Index out of range");
        }
        i
    }
}
impl SubscriptGet<&i64> for Range<i64> {
    type Value = i64;
    #[track_caller]
    fn ts_get(&self, i: &i64) -> i64 {
        self.ts_get(*i)
    }
}
macro_rules! range_of_range {
    ($($R:ty),*) => {$(
        /// `r[a..<b]` of a `Range<Int>`: the subrange, which must lie within `r` (a range's
        /// `SubSequence` is a range).
        impl SubscriptGet<$R> for Range<i64> {
            type Value = Range<i64>;
            #[track_caller]
            fn ts_get(&self, r: $R) -> Range<i64> {
                let (lo, hi) = r.ts_ends();
                let (lo, hi) = (lo.unwrap_or(self.start), hi.unwrap_or(self.end));
                if lo > hi || lo < self.start || hi > self.end {
                    panic!("Fatal error: Range out of bounds");
                }
                lo..hi
            }
        }
    )*};
}
range_of_range!(Range<i64>, RangeInclusive<i64>, RangeFrom<i64>, RangeTo<i64>, RangeToInclusive<i64>, RangeFull);
