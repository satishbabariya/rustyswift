//! Swift `+` and `+=` on Arrays and Strings.
//!
//! Rust's `Vec` implements neither `Add` nor `AddAssign`, and the runtime
//! cannot add them (orphan rule); `String + String` needs a borrowed right
//! operand. The compiler has three options, from most to least specific:
//!
//! * both operand types known: `a + b` on Arrays → `::rustyswift_rt::ts_concat(a, b)`,
//!   `a += b` → `::rustyswift_rt::ts_concat_assign(&mut a, b)` ([`SwiftConcat`] /
//!   [`SwiftConcatAssign`]); Strings may keep `a + &b` / `a += &b`;
//! * an operand type unknown: `a + b` → `(&&::rustyswift_rt::Plus::new(a, b)).ts_plus()`
//!   and `a += b` → `(&&::rustyswift_rt::PlusAssign::new(&mut a, b)).ts_plus_assign()`.
//!   Autoref specialization picks [`SwiftConcat`] (Arrays, Strings) when it
//!   applies and falls back to `Add` / `AddAssign` (numbers, user operators).
//!
//! Neither operand is consumed by Swift's `+`; the lowering passes what it
//! would pass to `+` (a moved local is moved). Right operands may be borrowed
//! (`&xs`, `&s`): their elements are cloned.

use std::cell::Cell;
use std::ops::{Add, AddAssign};

use crate::character::Character;

/// Swift `+` for Arrays and Strings: `::rustyswift_rt::ts_concat(a, b)`.
pub trait SwiftConcat<Rhs> {
    /// The result (`Vec<T>` or `String`).
    type Output;
    /// `self + rhs`.
    fn ts_concat(self, rhs: Rhs) -> Self::Output;
}

/// Swift `+=` for Arrays and Strings: `::rustyswift_rt::ts_concat_assign(&mut a, b)`.
pub trait SwiftConcatAssign<Rhs> {
    /// `self += rhs`.
    fn ts_concat_assign(&mut self, rhs: Rhs);
}

impl<T> SwiftConcatAssign<Vec<T>> for Vec<T> {
    fn ts_concat_assign(&mut self, mut rhs: Vec<T>) {
        self.append(&mut rhs)
    }
}
impl<T: Clone> SwiftConcatAssign<&Vec<T>> for Vec<T> {
    fn ts_concat_assign(&mut self, rhs: &Vec<T>) {
        self.extend_from_slice(rhs)
    }
}
impl<T: Clone> SwiftConcatAssign<&[T]> for Vec<T> {
    fn ts_concat_assign(&mut self, rhs: &[T]) {
        self.extend_from_slice(rhs)
    }
}
impl<T: Clone> SwiftConcatAssign<&mut [T]> for Vec<T> {
    fn ts_concat_assign(&mut self, rhs: &mut [T]) {
        self.extend_from_slice(rhs)
    }
}
impl<T, const N: usize> SwiftConcatAssign<[T; N]> for Vec<T> {
    fn ts_concat_assign(&mut self, rhs: [T; N]) {
        self.extend(rhs)
    }
}
// `xs + (1...3)`, `xs += 0..<n`: a range appends its elements
impl<T> SwiftConcatAssign<std::ops::Range<T>> for Vec<T>
where
    std::ops::Range<T>: Iterator<Item = T>,
{
    fn ts_concat_assign(&mut self, rhs: std::ops::Range<T>) {
        self.extend(rhs)
    }
}
impl<T> SwiftConcatAssign<std::ops::RangeInclusive<T>> for Vec<T>
where
    std::ops::RangeInclusive<T>: Iterator<Item = T>,
{
    fn ts_concat_assign(&mut self, rhs: std::ops::RangeInclusive<T>) {
        self.extend(rhs)
    }
}

macro_rules! string_rhs {
    ($($r:ty => |$s:ident, $x:ident| $push:expr),* $(,)?) => {$(
        impl SwiftConcatAssign<$r> for String {
            fn ts_concat_assign(&mut self, $x: $r) {
                let $s = self;
                $push
            }
        }
    )*};
}
string_rhs!(
    String => |s, r| s.push_str(&r),
    &String => |s, r| s.push_str(r),
    &str => |s, r| s.push_str(r),
    &mut String => |s, r| s.push_str(r),
    Character => |s, r| s.push_str(r.as_str()),
    char => |s, r| s.push(r),
);

/// Every `+=` impl gives a `+` impl for an owned left operand.
impl<L: SwiftConcatAssign<R> + ConcatLhs, R> SwiftConcat<R> for L {
    type Output = L;
    fn ts_concat(mut self, rhs: R) -> L {
        self.ts_concat_assign(rhs);
        self
    }
}

/// Marker for owned left operands of [`SwiftConcat`] (`Vec<T>`, `String`).
pub trait ConcatLhs {}
impl<T> ConcatLhs for Vec<T> {}
impl<T> ConcatLhs for crate::slice::ArraySlice<T> {}
// `slice + xs` appends to the slice (its indices are kept); `xs + slice` appends the elements
impl<T, R> SwiftConcatAssign<R> for crate::slice::ArraySlice<T>
where
    Vec<T>: SwiftConcatAssign<R>,
{
    fn ts_concat_assign(&mut self, rhs: R) {
        (**self).ts_concat_assign(rhs)
    }
}
impl<T> SwiftConcatAssign<crate::slice::ArraySlice<T>> for Vec<T> {
    fn ts_concat_assign(&mut self, rhs: crate::slice::ArraySlice<T>) {
        self.extend(rhs)
    }
}
impl<T: Clone> SwiftConcatAssign<&crate::slice::ArraySlice<T>> for Vec<T> {
    fn ts_concat_assign(&mut self, rhs: &crate::slice::ArraySlice<T>) {
        self.extend_from_slice(rhs)
    }
}
impl ConcatLhs for String {}

/// A borrowed Array on the left: `borrow xs + ys` copies `xs`.
impl<T: Clone, R> SwiftConcat<R> for &Vec<T>
where
    Vec<T>: SwiftConcatAssign<R>,
{
    type Output = Vec<T>;
    fn ts_concat(self, rhs: R) -> Vec<T> {
        self.clone().ts_concat(rhs)
    }
}
/// A borrowed `ArraySlice` on the left is copied.
impl<T: Clone, R> SwiftConcat<R> for &crate::slice::ArraySlice<T>
where
    Vec<T>: SwiftConcatAssign<R>,
{
    type Output = crate::slice::ArraySlice<T>;
    fn ts_concat(self, rhs: R) -> crate::slice::ArraySlice<T> {
        self.clone().ts_concat(rhs)
    }
}
/// A slice on the left (`xs[a..<b] + ys`) is copied.
impl<T: Clone, R> SwiftConcat<R> for &[T]
where
    Vec<T>: SwiftConcatAssign<R>,
{
    type Output = Vec<T>;
    fn ts_concat(self, rhs: R) -> Vec<T> {
        self.to_vec().ts_concat(rhs)
    }
}
/// A borrowed String on the left is copied.
impl<R> SwiftConcat<R> for &String
where
    String: SwiftConcatAssign<R>,
{
    type Output = String;
    fn ts_concat(self, rhs: R) -> String {
        self.clone().ts_concat(rhs)
    }
}
impl<R> SwiftConcat<R> for &str
where
    String: SwiftConcatAssign<R>,
{
    type Output = String;
    fn ts_concat(self, rhs: R) -> String {
        self.to_string().ts_concat(rhs)
    }
}

/// `a + b` on Arrays or Strings.
#[inline]
pub fn ts_concat<L: SwiftConcat<R>, R>(lhs: L, rhs: R) -> L::Output {
    lhs.ts_concat(rhs)
}

/// `a += b` on Arrays or Strings.
#[inline]
pub fn ts_concat_assign<L: SwiftConcatAssign<R> + ?Sized, R>(lhs: &mut L, rhs: R) {
    lhs.ts_concat_assign(rhs)
}

/// The `+` hook for operands of unknown type:
/// `(&&::rustyswift_rt::Plus::new(a, b)).ts_plus()`.
pub struct Plus<A, B>(Cell<Option<(A, B)>>);

impl<A, B> Plus<A, B> {
    /// Wraps the operands.
    #[inline]
    pub fn new(a: A, b: B) -> Self {
        Plus(Cell::new(Some((a, b))))
    }
    #[inline]
    fn take(&self) -> (A, B) {
        self.0.take().expect("ts_plus called twice")
    }
}

/// `+` priority 1: Array/String concatenation ([`SwiftConcat`]).
pub trait PlusConcat {
    /// The result.
    type Output;
    /// `a + b`.
    fn ts_plus(&self) -> Self::Output;
}
impl<A: SwiftConcat<B>, B> PlusConcat for &Plus<A, B> {
    type Output = A::Output;
    #[inline]
    fn ts_plus(&self) -> A::Output {
        let (a, b) = self.take();
        a.ts_concat(b)
    }
}

/// `+` priority 2: `Add` (numbers, user `+`).
pub trait PlusAdd {
    /// The result.
    type Output;
    /// `a + b`.
    fn ts_plus(&self) -> Self::Output;
}
impl<A: Add<B>, B> PlusAdd for Plus<A, B> {
    type Output = A::Output;
    #[inline]
    #[track_caller]
    fn ts_plus(&self) -> A::Output {
        let (a, b) = self.take();
        a + b
    }
}

/// The `+=` hook for operands of unknown type:
/// `(&&::rustyswift_rt::PlusAssign::new(&mut a, b)).ts_plus_assign()`.
pub struct PlusAssign<'a, A: ?Sized, B>(Cell<Option<(&'a mut A, B)>>);

impl<'a, A: ?Sized, B> PlusAssign<'a, A, B> {
    /// Wraps the operands.
    #[inline]
    pub fn new(a: &'a mut A, b: B) -> Self {
        PlusAssign(Cell::new(Some((a, b))))
    }
    #[inline]
    fn take(&self) -> (&'a mut A, B) {
        self.0.take().expect("ts_plus_assign called twice")
    }
}

/// `+=` priority 1: Array/String append ([`SwiftConcatAssign`]).
pub trait PlusAssignConcat {
    /// `a += b`.
    fn ts_plus_assign(&self);
}
impl<A: SwiftConcatAssign<B> + ?Sized, B> PlusAssignConcat for &PlusAssign<'_, A, B> {
    #[inline]
    fn ts_plus_assign(&self) {
        let (a, b) = self.take();
        a.ts_concat_assign(b)
    }
}

/// `+=` priority 2: `AddAssign`.
pub trait PlusAssignAdd {
    /// `a += b`.
    fn ts_plus_assign(&self);
}
impl<A: AddAssign<B> + ?Sized, B> PlusAssignAdd for PlusAssign<'_, A, B> {
    #[inline]
    #[track_caller]
    fn ts_plus_assign(&self) {
        let (a, b) = self.take();
        *a += b
    }
}
