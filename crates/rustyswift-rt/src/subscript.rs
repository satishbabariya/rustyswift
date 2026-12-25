//! Swift subscripts: `a[i]`, `a[lo..<hi]`, `dict[key]`, `a[i] = v`,
//! `dict[key, default: d]`.
//!
//! The compiler lowers subscripts to fully qualified calls (no method
//! resolution, no autoderef), so every trait here also has blanket impls for
//! `&S` and `&mut S`. That makes `a[i]` work when `a` is a `borrowing` (`&T`)
//! or `inout` (`&mut T`) parameter.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;
use std::ops::{Range, RangeFrom, RangeFull, RangeInclusive, RangeTo, RangeToInclusive};

use crate::util;

/// Marker for values that can be mutated through a subscript
/// (`a[i] = v`, `a[i] += 1`, `inout a[i]`).
///
/// It is implemented for owned containers and `&mut` borrows, but not for
/// shared borrows (`&S`). Assigning through a `borrowing` parameter's
/// subscript is therefore a compile error, not a runtime one.
#[diagnostic::on_unimplemented(
    message = "cannot assign through a subscript of `{Self}`",
    label = "this is a shared borrow; declare the parameter `inout` to mutate it"
)]
pub trait MutableSubscript {}

impl<T> MutableSubscript for Vec<T> {}
impl<T> MutableSubscript for [T] {}
impl<T, const N: usize> MutableSubscript for [T; N] {}
impl<K, V, S> MutableSubscript for HashMap<K, V, S> {}
impl<S: MutableSubscript + ?Sized> MutableSubscript for &mut S {}

/// Swift `subscript(i) -> Element { get set }` as a *place*.
///
/// The lowering is `a[i]` → `*::rustyswift_rt::Subscript::ts_at(&a, i)`, and for
/// assignment or `inout` targets `*::rustyswift_rt::Subscript::ts_at_mut(&mut a, i)`.
///
/// Implemented for:
/// * `Vec<T>`, `[T]` and `[T; N]` indexed by `i64` (`Output = T`). A negative or
///   out-of-bounds index traps with `Fatal error: Index out of range`.
/// * the same, indexed by `Range<i64>`, `RangeInclusive<i64>`, `RangeFrom<i64>`,
///   `RangeTo<i64>`, `RangeToInclusive<i64>` and `RangeFull` (`Output = [T]`;
///   Swift `ArraySlice`).
/// * `HashMap<K, V>` indexed by `K` or `&K` (`Output = V`). A missing key
///   traps, like Swift's `dict[key]!`. For Swift's `Optional`-returning
///   dictionary read, see [`SubscriptGet`]. For insertion, see [`SubscriptSet`].
///
/// There is no `usize` impl: two integer impls would make an unsuffixed
/// literal index (`xs[0]`) ambiguous. Interop code converts with `Int(u)`.
pub trait Subscript<I> {
    /// The element (or slice) type.
    type Output: ?Sized;
    /// Shared access to the element at `i` (the Swift getter, as a place).
    fn ts_at(&self, i: I) -> &Self::Output;
    /// Mutable access to the element at `i` (the Swift setter / `inout` access).
    fn ts_at_mut(&mut self, i: I) -> &mut Self::Output
    where
        Self: MutableSubscript;
}

impl<T> Subscript<i64> for [T] {
    type Output = T;
    #[track_caller]
    fn ts_at(&self, i: i64) -> &T {
        &self[util::index(i, self.len())]
    }
    #[track_caller]
    fn ts_at_mut(&mut self, i: i64) -> &mut T {
        let i = util::index(i, self.len());
        &mut self[i]
    }
}

/// Converts the Swift range kinds (with `i64` bounds) to a checked `usize` range.
/// Public so runtime methods can take "any range of indices" (`replaceSubrange`).
pub trait SliceRange {
    /// The range clamped-checked against a collection of `len` elements (traps when out of bounds).
    fn ts_bounds(&self, len: usize) -> Range<usize>;
}
impl SliceRange for Range<i64> {
    #[track_caller]
    fn ts_bounds(&self, len: usize) -> Range<usize> {
        util::bounds(self.start, self.end, len)
    }
}
impl SliceRange for RangeInclusive<i64> {
    #[track_caller]
    fn ts_bounds(&self, len: usize) -> Range<usize> {
        util::bounds(*self.start(), util::inclusive_end(*self.end()), len)
    }
}
impl SliceRange for RangeFrom<i64> {
    #[track_caller]
    fn ts_bounds(&self, len: usize) -> Range<usize> {
        util::bounds(self.start, util::int(len), len)
    }
}
impl SliceRange for RangeTo<i64> {
    #[track_caller]
    fn ts_bounds(&self, len: usize) -> Range<usize> {
        util::bounds(0, self.end, len)
    }
}
impl SliceRange for RangeToInclusive<i64> {
    #[track_caller]
    fn ts_bounds(&self, len: usize) -> Range<usize> {
        util::bounds(0, util::inclusive_end(self.end), len)
    }
}
impl SliceRange for RangeFull {
    fn ts_bounds(&self, len: usize) -> Range<usize> {
        0..len
    }
}

macro_rules! slice_range_impls {
    ($($R:ty),*) => {$(
        impl<T> Subscript<$R> for [T] {
            type Output = [T];
            #[track_caller]
            fn ts_at(&self, r: $R) -> &[T] {
                &self[r.ts_bounds(self.len())]
            }
            #[track_caller]
            fn ts_at_mut(&mut self, r: $R) -> &mut [T] {
                let b = r.ts_bounds(self.len());
                &mut self[b]
            }
        }
        impl<T: Clone> SubscriptGet<$R> for [T] {
            type Value = crate::slice::ArraySlice<T>;
            #[track_caller]
            fn ts_get(&self, r: $R) -> crate::slice::ArraySlice<T> {
                let b = r.ts_bounds(self.len());
                crate::slice::ArraySlice::ts_new(util::int(b.start), self[b].to_vec())
            }
        }
    )*};
}
slice_range_impls!(
    Range<i64>,
    RangeInclusive<i64>,
    RangeFrom<i64>,
    RangeTo<i64>,
    RangeToInclusive<i64>,
    RangeFull
);

impl<T, I> Subscript<I> for Vec<T>
where
    [T]: Subscript<I>,
{
    type Output = <[T] as Subscript<I>>::Output;
    #[track_caller]
    fn ts_at(&self, i: I) -> &Self::Output {
        self.as_slice().ts_at(i)
    }
    #[track_caller]
    fn ts_at_mut(&mut self, i: I) -> &mut Self::Output {
        self.as_mut_slice().ts_at_mut(i)
    }
}

impl<T, I, const N: usize> Subscript<I> for [T; N]
where
    [T]: Subscript<I>,
{
    type Output = <[T] as Subscript<I>>::Output;
    #[track_caller]
    fn ts_at(&self, i: I) -> &Self::Output {
        self.as_slice().ts_at(i)
    }
    #[track_caller]
    fn ts_at_mut(&mut self, i: I) -> &mut Self::Output {
        self.as_mut_slice().ts_at_mut(i)
    }
}

impl<K: Eq + Hash, V, Q: Borrow<K>> Subscript<Q> for HashMap<K, V> {
    type Output = V;
    #[track_caller]
    fn ts_at(&self, k: Q) -> &V {
        self.get(k.borrow()).unwrap_or_else(|| missing_key())
    }
    #[track_caller]
    fn ts_at_mut(&mut self, k: Q) -> &mut V {
        self.get_mut(k.borrow()).unwrap_or_else(|| missing_key())
    }
}

#[track_caller]
fn missing_key() -> ! {
    panic!("Fatal error: Unexpectedly found nil while unwrapping an Optional value")
}

impl<S: Subscript<I> + ?Sized, I> Subscript<I> for &S {
    type Output = S::Output;
    #[track_caller]
    fn ts_at(&self, i: I) -> &Self::Output {
        (**self).ts_at(i)
    }
    fn ts_at_mut(&mut self, _i: I) -> &mut Self::Output
    where
        Self: MutableSubscript,
    {
        // `&S: MutableSubscript` never holds, so this cannot be called.
        unreachable!("rustyswift_rt: ts_at_mut through a shared borrow")
    }
}

impl<S: Subscript<I> + MutableSubscript + ?Sized, I> Subscript<I> for &mut S {
    type Output = S::Output;
    #[track_caller]
    fn ts_at(&self, i: I) -> &Self::Output {
        (**self).ts_at(i)
    }
    #[track_caller]
    fn ts_at_mut(&mut self, i: I) -> &mut Self::Output {
        (**self).ts_at_mut(i)
    }
}

/// Swift subscript *read as a value* (a copy, Swift semantics):
/// `::rustyswift_rt::SubscriptGet::ts_get(&a, i)`.
///
/// This is the proposed lowering for an rvalue `a[i]` whose result is used as
/// a value (a `let` initializer, an argument, the left side of `??`, `if let`,
/// a return value):
/// * `[T]`/`Vec<T>`/`[T; N]` by `i64` → `T` (cloned), trapping when out of range.
/// * the same by any range kind → an [`ArraySlice`](crate::slice::ArraySlice) that keeps the indices.
/// * `HashMap<K, V>` by `K` or `&K` → `Option<V>` (cloned). This is Swift's
///   `Optional`-returning dictionary subscript, so `dict[k] ?? 0`,
///   `if let v = dict[k]` and `dict[k]!` work.
pub trait SubscriptGet<I> {
    /// The value type produced by the read.
    type Value;
    /// Reads (clones) the element at `i`.
    fn ts_get(&self, i: I) -> Self::Value;
}

impl<T: Clone> SubscriptGet<i64> for [T] {
    type Value = T;
    #[track_caller]
    fn ts_get(&self, i: i64) -> T {
        self[util::index(i, self.len())].clone()
    }
}
/// A borrowed index, a closure parameter over `xs.indices` (`min(by: { xs[$0] < xs[$1] })`).
impl<T: Clone> SubscriptGet<&i64> for [T] {
    type Value = T;
    #[track_caller]
    fn ts_get(&self, i: &i64) -> T {
        self[util::index(*i, self.len())].clone()
    }
}
impl<T, I> SubscriptGet<I> for Vec<T>
where
    [T]: SubscriptGet<I>,
{
    type Value = <[T] as SubscriptGet<I>>::Value;
    #[track_caller]
    fn ts_get(&self, i: I) -> Self::Value {
        self.as_slice().ts_get(i)
    }
}
impl<T, I, const N: usize> SubscriptGet<I> for [T; N]
where
    [T]: SubscriptGet<I>,
{
    type Value = <[T] as SubscriptGet<I>>::Value;
    #[track_caller]
    fn ts_get(&self, i: I) -> Self::Value {
        self.as_slice().ts_get(i)
    }
}
impl<K: Eq + Hash, V: Clone, Q: Borrow<K>> SubscriptGet<Q> for HashMap<K, V> {
    type Value = Option<V>;
    fn ts_get(&self, k: Q) -> Option<V> {
        self.get(k.borrow()).cloned()
    }
}
impl<S: SubscriptGet<I> + ?Sized, I> SubscriptGet<I> for &S {
    type Value = S::Value;
    #[track_caller]
    fn ts_get(&self, i: I) -> S::Value {
        (**self).ts_get(i)
    }
}
impl<S: SubscriptGet<I> + ?Sized, I> SubscriptGet<I> for &mut S {
    type Value = S::Value;
    #[track_caller]
    fn ts_get(&self, i: I) -> S::Value {
        (**self).ts_get(i)
    }
}

/// Swift subscript *assignment* `a[i] = v`:
/// `::rustyswift_rt::SubscriptSet::ts_set(&mut a, i, v)`.
///
/// This is the proposed lowering for a plain `=` whose target is a subscript.
/// It is needed because a dictionary assignment inserts or removes, which a
/// `&mut V` place cannot do:
/// * `[T]`/`Vec<T>` by `i64` with a `T` value: overwrite (traps out of range).
/// * `Vec<T>` by `Range<i64>`/`RangeInclusive<i64>` with a `Vec<T>` value:
///   replace the subrange (it may change the length), like Swift `replaceSubrange`.
/// * `HashMap<K, V>` by `K` with a `V` value: insert or overwrite.
/// * `HashMap<K, V>` by `K` with an `Option<V>` value: `Some` inserts,
///   `None` removes (`dict[k] = nil`).
pub trait SubscriptSet<I, V> {
    /// Stores `v` at `i`.
    fn ts_set(&mut self, i: I, v: V);
}

impl<T> SubscriptSet<i64, T> for [T] {
    #[track_caller]
    fn ts_set(&mut self, i: i64, v: T) {
        let i = util::index(i, self.len());
        self[i] = v;
    }
}
impl<T> SubscriptSet<i64, T> for Vec<T> {
    #[track_caller]
    fn ts_set(&mut self, i: i64, v: T) {
        self.as_mut_slice().ts_set(i, v)
    }
}
impl<T, const N: usize> SubscriptSet<i64, T> for [T; N] {
    #[track_caller]
    fn ts_set(&mut self, i: i64, v: T) {
        self.as_mut_slice().ts_set(i, v)
    }
}
impl<T> SubscriptSet<Range<i64>, Vec<T>> for Vec<T> {
    #[track_caller]
    fn ts_set(&mut self, r: Range<i64>, v: Vec<T>) {
        let b = r.ts_bounds(self.len());
        self.splice(b, v);
    }
}
impl<T> SubscriptSet<RangeInclusive<i64>, Vec<T>> for Vec<T> {
    #[track_caller]
    fn ts_set(&mut self, r: RangeInclusive<i64>, v: Vec<T>) {
        let b = r.ts_bounds(self.len());
        self.splice(b, v);
    }
}
impl<T> SubscriptSet<Range<i64>, crate::slice::ArraySlice<T>> for Vec<T> {
    #[track_caller]
    fn ts_set(&mut self, r: Range<i64>, v: crate::slice::ArraySlice<T>) {
        let b = r.ts_bounds(self.len());
        self.splice(b, v.ts_into_vec());
    }
}
impl<T> SubscriptSet<RangeInclusive<i64>, crate::slice::ArraySlice<T>> for Vec<T> {
    #[track_caller]
    fn ts_set(&mut self, r: RangeInclusive<i64>, v: crate::slice::ArraySlice<T>) {
        let b = r.ts_bounds(self.len());
        self.splice(b, v.ts_into_vec());
    }
}
impl<K: Eq + Hash, V> SubscriptSet<K, V> for HashMap<K, V> {
    fn ts_set(&mut self, k: K, v: V) {
        self.insert(k, v);
    }
}
impl<K: Eq + Hash, V> SubscriptSet<K, Option<V>> for HashMap<K, V> {
    fn ts_set(&mut self, k: K, v: Option<V>) {
        match v {
            Some(v) => {
                self.insert(k, v);
            }
            None => {
                self.remove(&k);
            }
        }
    }
}
impl<S: SubscriptSet<I, V> + ?Sized, I, V> SubscriptSet<I, V> for &mut S {
    #[track_caller]
    fn ts_set(&mut self, i: I, v: V) {
        (**self).ts_set(i, v)
    }
}

/// Swift `dict[key, default: d]`.
///
/// Proposed lowering: as an rvalue, `::rustyswift_rt::SubscriptDefault::ts_get_default(&d, k, v)`.
/// As an assignment, compound-assignment or `inout` target,
/// `*::rustyswift_rt::SubscriptDefault::ts_at_default(&mut d, k, v)`, which inserts
/// `v` first when the key is missing, so `counts[w, default: 0] += 1` works.
pub trait SubscriptDefault<K, V> {
    /// Reads `self[k]`, or `default` when the key is missing.
    fn ts_get_default(&self, k: K, default: V) -> V;
    /// Mutable access to `self[k]`, inserting `default` first when it is missing.
    fn ts_at_default(&mut self, k: K, default: V) -> &mut V
    where
        Self: MutableSubscript;
}

impl<K: Eq + Hash, V: Clone> SubscriptDefault<K, V> for HashMap<K, V> {
    fn ts_get_default(&self, k: K, default: V) -> V {
        self.get(&k).cloned().unwrap_or(default)
    }
    fn ts_at_default(&mut self, k: K, default: V) -> &mut V {
        self.entry(k).or_insert(default)
    }
}
impl<S: SubscriptDefault<K, V> + ?Sized, K, V> SubscriptDefault<K, V> for &S {
    fn ts_get_default(&self, k: K, default: V) -> V {
        (**self).ts_get_default(k, default)
    }
    fn ts_at_default(&mut self, _k: K, _default: V) -> &mut V
    where
        Self: MutableSubscript,
    {
        unreachable!("rustyswift_rt: ts_at_default through a shared borrow")
    }
}
impl<S: SubscriptDefault<K, V> + MutableSubscript + ?Sized, K, V> SubscriptDefault<K, V> for &mut S {
    fn ts_get_default(&self, k: K, default: V) -> V {
        (**self).ts_get_default(k, default)
    }
    fn ts_at_default(&mut self, k: K, default: V) -> &mut V {
        (**self).ts_at_default(k, default)
    }
}
