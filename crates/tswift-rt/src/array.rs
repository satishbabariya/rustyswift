//! Swift `Array` mutation (`Vec<T>`) and `MutableCollection` operations (`[T]`).

use crate::sequence::{ordering_from, partial};
use crate::util;

/// Swift `Array` mutating methods on `Vec<T>`.
pub trait SwiftArray {
    /// Swift `Element`.
    type Element;
    /// Swift `append(_:)` (renamed: collides with `Vec::append(&mut Vec)`).
    fn ts_append(&mut self, x: Self::Element);
    /// Swift `append(contentsOf:)`.
    fn append__contentsOf<I: IntoIterator<Item = Self::Element>>(&mut self, xs: I);
    /// Swift `insert(_:at:)`. `i` may equal `count`.
    fn insert___at(&mut self, x: Self::Element, i: i64);
    /// Swift `insert(contentsOf:at:)`. `i` may equal `count`.
    fn insert__contentsOf_at<I: IntoIterator<Item = Self::Element>>(&mut self, xs: I, i: i64);
    /// Swift `remove(at:)`, returning the removed element.
    fn remove__at(&mut self, i: i64) -> Self::Element;
    /// Swift `removeFirst()` (traps when empty).
    fn removeFirst(&mut self) -> Self::Element;
    /// Swift `removeLast()` (traps when empty).
    fn removeLast(&mut self) -> Self::Element;
    /// Swift `removeFirst(_:)` (arity overload: the compiler renames 1-argument `removeFirst`).
    fn ts_removeFirst_1(&mut self, k: i64);
    /// Swift `removeLast(_:)` (arity overload: the compiler renames 1-argument `removeLast`).
    fn ts_removeLast_1(&mut self, k: i64);
    /// Swift `popLast()`.
    fn popLast(&mut self) -> Option<Self::Element>;
    /// Swift `removeAll()`.
    fn removeAll(&mut self);
    /// Swift `removeAll(keepingCapacity:)`.
    fn removeAll__keepingCapacity(&mut self, keep: bool);
    /// Swift `removeAll(where:)`. The predicate receives a clone of each element.
    fn removeAll__where<F: FnMut(Self::Element) -> bool>(&mut self, f: F)
    where
        Self::Element: Clone;
    /// Swift `capacity` (renamed: collides with `Vec::capacity`, which returns `usize`).
    fn ts_capacity(&self) -> i64;
    /// Swift `reserveCapacity(_:)`.
    fn reserveCapacity(&mut self, n: i64);
    /// Swift `removeSubrange(_:)` (a `Range` or `ClosedRange` of indices).
    fn removeSubrange<R: crate::slice::RangeEnds>(&mut self, r: R);
    /// Swift `replaceSubrange(_:with:)`.
    fn replaceSubrange___with<R: crate::slice::RangeEnds, I: IntoIterator<Item = Self::Element>>(&mut self, r: R, xs: I);
}

/// The `usize` bounds of a Swift subrange of a collection of `len` elements; traps when the
/// range does not lie within it, as Swift does.
#[track_caller]
fn subrange_bounds<R: crate::slice::RangeEnds>(r: &R, len: usize) -> std::ops::Range<usize> {
    let (lo, hi) = r.ts_ends();
    let (lo, hi) = (lo.unwrap_or(0), hi.unwrap_or(len as i64));
    if lo < 0 || hi < lo || hi > len as i64 {
        panic!("Fatal error: Array index is out of range");
    }
    lo as usize..hi as usize
}

impl<T> SwiftArray for Vec<T> {
    type Element = T;
    fn ts_append(&mut self, x: T) {
        self.push(x)
    }
    fn append__contentsOf<I: IntoIterator<Item = T>>(&mut self, xs: I) {
        self.extend(xs)
    }
    #[track_caller]
    fn insert___at(&mut self, x: T, i: i64) {
        let i = util::insertion_index(i, self.len());
        self.insert(i, x)
    }
    #[track_caller]
    fn insert__contentsOf_at<I: IntoIterator<Item = T>>(&mut self, xs: I, i: i64) {
        let i = util::insertion_index(i, self.len());
        self.splice(i..i, xs);
    }
    #[track_caller]
    fn remove__at(&mut self, i: i64) -> T {
        let i = util::index(i, self.len());
        self.remove(i)
    }
    #[track_caller]
    fn removeFirst(&mut self) -> T {
        if self.is_empty() {
            panic!("Fatal error: Can't remove first element from an empty collection");
        }
        self.remove(0)
    }
    #[track_caller]
    fn removeLast(&mut self) -> T {
        self.pop()
            .unwrap_or_else(|| panic!("Fatal error: Can't remove last element from an empty collection"))
    }
    #[track_caller]
    fn ts_removeFirst_1(&mut self, k: i64) {
        let k = util::count(k, "remove");
        if k > self.len() {
            panic!("Fatal error: Can't remove more items from a collection than it contains");
        }
        self.drain(..k);
    }
    #[track_caller]
    fn ts_removeLast_1(&mut self, k: i64) {
        let k = util::count(k, "remove");
        if k > self.len() {
            panic!("Fatal error: Can't remove more items from a collection than it contains");
        }
        self.truncate(self.len() - k);
    }
    fn popLast(&mut self) -> Option<T> {
        self.pop()
    }
    fn removeAll(&mut self) {
        self.clear()
    }
    fn removeAll__keepingCapacity(&mut self, keep: bool) {
        self.clear();
        if !keep {
            self.shrink_to_fit();
        }
    }
    fn removeAll__where<F: FnMut(T) -> bool>(&mut self, mut f: F)
    where
        T: Clone,
    {
        self.retain(|e| !f(e.clone()))
    }
    fn ts_capacity(&self) -> i64 {
        self.capacity() as i64
    }
    #[track_caller]
    fn reserveCapacity(&mut self, n: i64) {
        let n = util::count(n, "reserve");
        self.reserve(n.saturating_sub(self.len()))
    }
    #[track_caller]
    fn removeSubrange<R: crate::slice::RangeEnds>(&mut self, r: R) {
        let b = subrange_bounds(&r, self.len());
        self.drain(b);
    }
    #[track_caller]
    fn replaceSubrange___with<R: crate::slice::RangeEnds, I: IntoIterator<Item = T>>(&mut self, r: R, xs: I) {
        let b = subrange_bounds(&r, self.len());
        self.splice(b, xs);
    }
}

/// Swift `MutableCollection` operations on `[T]` (so also `Vec<T>`, `[T; N]`
/// and mutable slices `a[lo..<hi]`). Swift `reverse()` is Rust's inherent
/// `[T]::reverse` with identical meaning, so it is not redefined.
pub trait SwiftMutableCollection {
    /// Swift `Element`.
    type Element;
    /// Swift `sort()` (renamed: the inherent `[T]::sort` requires `Ord`, so it
    /// would reject `[Double]`). Stable.
    fn ts_sort(&mut self)
    where
        Self::Element: PartialOrd;
    /// Swift `sort(by:)`. The closure is `areInIncreasingOrder(&a, &b)`.
    fn sort__by<F: FnMut(&Self::Element, &Self::Element) -> bool>(&mut self, f: F);
    /// Swift `swapAt(_:_:)`.
    fn swapAt(&mut self, i: i64, j: i64);
    /// Swift `partition(by:)`: moves the elements that satisfy the predicate to the end and
    /// returns the index of the first of them. Swift's algorithm, so the order of the elements
    /// afterwards is Swift's too.
    fn partition__by<F: FnMut(Self::Element) -> bool>(&mut self, f: F) -> i64
    where
        Self::Element: Clone;
}

impl<T> SwiftMutableCollection for [T] {
    type Element = T;
    fn ts_sort(&mut self)
    where
        T: PartialOrd,
    {
        self.sort_by(partial)
    }
    fn sort__by<F: FnMut(&T, &T) -> bool>(&mut self, mut f: F) {
        self.sort_by(|a, b| ordering_from(&mut f, a, b))
    }
    #[track_caller]
    fn swapAt(&mut self, i: i64, j: i64) {
        let (i, j) = (util::index(i, self.len()), util::index(j, self.len()));
        self.swap(i, j)
    }
    fn partition__by<F: FnMut(T) -> bool>(&mut self, mut second: F) -> i64
    where
        T: Clone,
    {
        // `MutableCollection where Self: BidirectionalCollection`: walk in from both ends
        let (mut lo, mut hi) = (0usize, self.len());
        loop {
            loop {
                if lo == hi {
                    return lo as i64;
                }
                if second(self[lo].clone()) {
                    break;
                }
                lo += 1;
            }
            loop {
                hi -= 1;
                if lo == hi {
                    return lo as i64;
                }
                if !second(self[hi].clone()) {
                    break;
                }
            }
            self.swap(lo, hi);
            lo += 1;
        }
    }
}

/// Swift `Array(repeating:count:)` / `String(repeating:count:)`, as the
/// associated function `init__repeating_count`, e.g.
/// `Vec::init__repeating_count(0, 3)` or `String::init__repeating_count("ab", 2)`.
pub trait SwiftRepeating<E>: Sized {
    /// Swift `init(repeating:count:)`.
    fn init__repeating_count(repeating: E, count: i64) -> Self;
}

impl<T: Clone> SwiftRepeating<T> for Vec<T> {
    #[track_caller]
    fn init__repeating_count(repeating: T, count: i64) -> Self {
        vec![repeating; util::count(count, "repeat")]
    }
}
impl SwiftRepeating<String> for String {
    #[track_caller]
    fn init__repeating_count(repeating: String, count: i64) -> Self {
        repeating.repeat(util::count(count, "repeat"))
    }
}
impl SwiftRepeating<&str> for String {
    #[track_caller]
    fn init__repeating_count(repeating: &str, count: i64) -> Self {
        repeating.repeat(util::count(count, "repeat"))
    }
}
impl SwiftRepeating<char> for String {
    #[track_caller]
    fn init__repeating_count(repeating: char, count: i64) -> Self {
        std::iter::repeat_n(repeating, util::count(count, "repeat")).collect()
    }
}
impl SwiftRepeating<crate::character::Character> for String {
    #[track_caller]
    fn init__repeating_count(repeating: crate::character::Character, count: i64) -> Self {
        repeating.as_str().repeat(util::count(count, "repeat"))
    }
}
