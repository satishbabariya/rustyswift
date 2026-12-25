//! Swift comparison semantics for text: `==`, `!=`, `<`, `<=`, `>`, `>=`,
//! pattern matching (`~=`) and hashing under **canonical equivalence**.
//!
//! Rust's `==` on `String` is inherent byte equality and cannot be changed, so
//! the compiler emits Swift's comparison operators as a method call on a
//! [`Cmp`] wrapper:
//!
//! ```text
//! a == b   →   ::rustyswift_rt::Cmp(&a, &b).ts_eq()
//! a != b   →   ::rustyswift_rt::Cmp(&a, &b).ts_ne()
//! a <  b   →   ::rustyswift_rt::Cmp(&a, &b).ts_lt()     (ts_le, ts_gt, ts_ge)
//! ```
//!
//! Method resolution (autoref specialization, as in [`crate::Describe`]) picks:
//! 1. [`CmpTextEq`]/[`CmpTextOrd`] (by-value receiver) when both operands are
//!    text (`String`, `str`, `Character`, `char`, or references to them), and
//!    [`CmpTextEq`] also for `Option`s and `Vec`s of text: canonical
//!    equivalence, NFC scalar order;
//! 2. otherwise [`CmpValueEq`]/[`CmpValueOrd`] (by-reference receiver, probed
//!    later): plain `PartialEq`/`PartialOrd`, exactly what `a == b` did.
//!
//! The choice is made from the static types at the call site. Inside generic
//! code (`T: Equatable` → `T: PartialEq`) the operands are not known to be
//! text, so the `PartialEq` impl is used: for `T = String` that is byte
//! equality. Derived `Equatable`/`Hashable`/`Comparable` on user types and
//! `Dictionary`/`Set` keys also use Rust's byte-wise `String` impls; see
//! `docs/DESIGN.md` ("Unicode strings") and [`StringKey`].

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::ops::{Range, RangeInclusive};

use crate::character::Character;
use crate::string::StrPiece;
use crate::unicode;

/// Swift `==` on two strings (canonical equivalence): `"caf\u{E9}" == "cafe\u{301}"`.
pub fn ts_eq<A: StrPiece + ?Sized, B: StrPiece + ?Sized>(a: &A, b: &B) -> bool {
    a.with_str(|a| b.with_str(|b| unicode::canonical_eq(a, b)))
}

/// Swift's `String` ordering: the Unicode scalar values of the NFC forms, lexicographically.
pub fn ts_cmp<A: StrPiece + ?Sized, B: StrPiece + ?Sized>(a: &A, b: &B) -> Ordering {
    a.with_str(|a| b.with_str(|b| unicode::canonical_cmp(a, b)))
}

/// Swift `hash(into:)` for strings: canonically equivalent strings hash alike.
pub fn ts_hash<A: StrPiece + ?Sized, H: Hasher>(a: &A, state: &mut H) {
    a.with_str(|a| unicode::canonical_hash(a, state))
}

/// The operands of a lowered comparison operator; see the module docs.
pub struct Cmp<'a, L: ?Sized, R: ?Sized>(pub &'a L, pub &'a R);

impl<L: ?Sized, R: ?Sized> Clone for Cmp<'_, L, R> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<L: ?Sized, R: ?Sized> Copy for Cmp<'_, L, R> {}

/// A comparison operand that may be a borrow of the Swift value: a loop variable over a
/// borrowed collection is `&T` for a `T` that is not `Copy` (`Unref` keeps it), where its Swift
/// type is `T`. `CmpOperand(&x).ts_operand()` is `&T` either way, so `x == y` compares two `T`s.
/// Picked like [`crate::Unref`]: [`CmpOperandRef`] by value first, then [`CmpOperandKeep`].
pub struct CmpOperand<'a, T: ?Sized>(pub &'a T);

/// `&&T` → `&T`.
pub trait CmpOperandRef<'a, T: ?Sized> {
    fn ts_operand(self) -> &'a T;
}
impl<'a, 'b: 'a, T: ?Sized> CmpOperandRef<'a, T> for CmpOperand<'a, &'b T> {
    #[inline]
    fn ts_operand(self) -> &'a T {
        self.0
    }
}

/// Anything else: unchanged.
pub trait CmpOperandKeep<'a, T: ?Sized> {
    fn ts_operand(&self) -> &'a T;
}
impl<'a, T: ?Sized> CmpOperandKeep<'a, T> for CmpOperand<'a, T> {
    #[inline]
    fn ts_operand(&self) -> &'a T {
        self.0
    }
}

/// Equality of text operands (canonical equivalence). Priority 1.
pub trait CmpTextEq {
    /// Swift `==`.
    fn ts_eq(self) -> bool;
    /// Swift `!=`.
    fn ts_ne(self) -> bool
    where
        Self: Sized,
    {
        !self.ts_eq()
    }
}
/// Ordering of text operands (NFC scalar order). Priority 1.
pub trait CmpTextOrd {
    /// Swift `<`.
    fn ts_lt(self) -> bool;
    /// Swift `<=`.
    fn ts_le(self) -> bool;
    /// Swift `>`.
    fn ts_gt(self) -> bool;
    /// Swift `>=`.
    fn ts_ge(self) -> bool;
}

/// Text in the sense of [`CmpTextEq`]: `String`, `str`, `Character`, `char` and references.
pub trait Text: StrPiece {}
impl Text for str {}
impl Text for String {}
impl Text for char {}
impl Text for Character {}
impl<T: Text + ?Sized> Text for &T {}
impl<T: Text + ?Sized> Text for &mut T {}

impl<L: Text + ?Sized, R: Text + ?Sized> CmpTextEq for Cmp<'_, L, R> {
    fn ts_eq(self) -> bool {
        ts_eq(self.0, self.1)
    }
}
impl<L: Text, R: Text> CmpTextEq for Cmp<'_, Option<L>, Option<R>> {
    fn ts_eq(self) -> bool {
        match (self.0, self.1) {
            (Some(a), Some(b)) => ts_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}
impl<L: Text, R: Text> CmpTextEq for Cmp<'_, Vec<L>, Vec<R>> {
    fn ts_eq(self) -> bool {
        self.0.len() == self.1.len() && self.0.iter().zip(self.1).all(|(a, b)| ts_eq(a, b))
    }
}
impl<L: Text + ?Sized, R: Text + ?Sized> CmpTextOrd for Cmp<'_, L, R> {
    fn ts_lt(self) -> bool {
        ts_cmp(self.0, self.1).is_lt()
    }
    fn ts_le(self) -> bool {
        ts_cmp(self.0, self.1).is_le()
    }
    fn ts_gt(self) -> bool {
        ts_cmp(self.0, self.1).is_gt()
    }
    fn ts_ge(self) -> bool {
        ts_cmp(self.0, self.1).is_ge()
    }
}

/// Equality of anything else: `PartialEq`, as plain `==`. Priority 2.
pub trait CmpValueEq<L: ?Sized, R: ?Sized> {
    /// `==`.
    fn ts_eq(&self) -> bool
    where
        L: PartialEq<R>;
    /// `!=`.
    fn ts_ne(&self) -> bool
    where
        L: PartialEq<R>;
}
impl<L: ?Sized, R: ?Sized> CmpValueEq<L, R> for Cmp<'_, L, R> {
    #[inline]
    fn ts_eq(&self) -> bool
    where
        L: PartialEq<R>,
    {
        self.0 == self.1
    }
    #[inline]
    fn ts_ne(&self) -> bool
    where
        L: PartialEq<R>,
    {
        self.0 != self.1
    }
}

/// Ordering of anything else: `PartialOrd`, as plain `<`. Priority 2.
pub trait CmpValueOrd<L: ?Sized, R: ?Sized> {
    /// `<`.
    fn ts_lt(&self) -> bool
    where
        L: PartialOrd<R>;
    /// `<=`.
    fn ts_le(&self) -> bool
    where
        L: PartialOrd<R>;
    /// `>`.
    fn ts_gt(&self) -> bool
    where
        L: PartialOrd<R>;
    /// `>=`.
    fn ts_ge(&self) -> bool
    where
        L: PartialOrd<R>;
}
impl<L: ?Sized, R: ?Sized> CmpValueOrd<L, R> for Cmp<'_, L, R> {
    #[inline]
    fn ts_lt(&self) -> bool
    where
        L: PartialOrd<R>,
    {
        self.0 < self.1
    }
    #[inline]
    fn ts_le(&self) -> bool
    where
        L: PartialOrd<R>,
    {
        self.0 <= self.1
    }
    #[inline]
    fn ts_gt(&self) -> bool
    where
        L: PartialOrd<R>,
    {
        self.0 > self.1
    }
    #[inline]
    fn ts_ge(&self) -> bool
    where
        L: PartialOrd<R>,
    {
        self.0 >= self.1
    }
}

// ───────────────────────────────────────────── pattern matching (`~=`)

/// Swift's `pattern ~= value` for text subjects: `case "a":` and
/// `case "a"..."z":` in a `switch` over a `Character` or `String`. Lowered as
/// a match guard: `_ if ::rustyswift_rt::ts_matches(&pattern, &subject)`.
pub trait SwiftPattern<V: ?Sized> {
    /// Does `value` match this pattern?
    fn ts_matches(&self, value: &V) -> bool;
}

/// The matched value `v` as the type of `pattern` (`Cmp(&p, ts_pattern_ref(&p, &v)).ts_eq()`,
/// the comparison `==` makes: canonical for text, element by element for arrays of it).
pub fn ts_pattern_ref<'a, T: ?Sized, V: PatternOperand<T> + ?Sized>(_pattern: &T, value: &'a V) -> &'a T {
    value.ts_pattern_operand()
}

/// A matched value as the pattern's type `T`: `T` itself, or a reference to it (one or two
/// levels: a binding made through a borrowed subject).
pub trait PatternOperand<T: ?Sized> {
    fn ts_pattern_operand(&self) -> &T;
}
impl<T: ?Sized> PatternOperand<T> for T {
    fn ts_pattern_operand(&self) -> &T {
        self
    }
}
impl<T: ?Sized> PatternOperand<T> for &T {
    fn ts_pattern_operand(&self) -> &T {
        self
    }
}
impl<T: ?Sized> PatternOperand<T> for &&T {
    fn ts_pattern_operand(&self) -> &T {
        self
    }
}

/// `pattern ~= value`; see [`SwiftPattern`].
pub fn ts_matches<P: SwiftPattern<V> + ?Sized, V: ?Sized>(pattern: &P, value: &V) -> bool {
    pattern.ts_matches(value)
}

impl<P: Text + ?Sized, V: Text + ?Sized> SwiftPattern<V> for P {
    fn ts_matches(&self, value: &V) -> bool {
        ts_eq(self, value)
    }
}
impl<P: Text, V: Text + ?Sized> SwiftPattern<V> for RangeInclusive<P> {
    fn ts_matches(&self, value: &V) -> bool {
        ts_cmp(self.start(), value).is_le() && ts_cmp(value, self.end()).is_le()
    }
}
impl<P: Text, V: Text + ?Sized> SwiftPattern<V> for Range<P> {
    fn ts_matches(&self, value: &V) -> bool {
        ts_cmp(&self.start, value).is_le() && ts_cmp(value, &self.end).is_lt()
    }
}
impl<P: Text, V: Text + ?Sized> SwiftPattern<V> for std::ops::RangeFrom<P> {
    fn ts_matches(&self, value: &V) -> bool {
        ts_cmp(&self.start, value).is_le()
    }
}
impl<P: Text, V: Text + ?Sized> SwiftPattern<V> for std::ops::RangeTo<P> {
    fn ts_matches(&self, value: &V) -> bool {
        ts_cmp(value, &self.end).is_lt()
    }
}
impl<P: Text, V: Text + ?Sized> SwiftPattern<V> for std::ops::RangeToInclusive<P> {
    fn ts_matches(&self, value: &V) -> bool {
        ts_cmp(value, &self.end).is_le()
    }
}

// ───────────────────────────────────────────── canonical keys

/// A `String` whose `Eq`, `Ord` and `Hash` use canonical equivalence: the
/// opt-in key type for a `Dictionary`/`Set` that must treat `"caf\u{E9}"` and
/// `"cafe\u{301}"` as the same key. Plain `String` keys compare bytes (see
/// `docs/DESIGN.md`). It derefs to `String`. It deliberately has no
/// `Borrow<str>`: a borrowed form must hash like the owner, and `str` hashes bytes.
#[derive(Clone, Default)]
pub struct StringKey(pub String);

impl StringKey {
    /// Wraps a string.
    pub fn new(s: impl Into<String>) -> Self {
        StringKey(s.into())
    }
    /// The string, unchanged (not normalized).
    pub fn into_string(self) -> String {
        self.0
    }
}
impl std::ops::Deref for StringKey {
    type Target = String;
    fn deref(&self) -> &String {
        &self.0
    }
}
impl From<String> for StringKey {
    fn from(s: String) -> Self {
        StringKey(s)
    }
}
impl From<&str> for StringKey {
    fn from(s: &str) -> Self {
        StringKey(s.to_string())
    }
}
impl From<StringKey> for String {
    fn from(k: StringKey) -> Self {
        k.0
    }
}
impl PartialEq for StringKey {
    fn eq(&self, other: &Self) -> bool {
        unicode::canonical_eq(&self.0, &other.0)
    }
}
impl Eq for StringKey {}
impl PartialOrd for StringKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for StringKey {
    fn cmp(&self, other: &Self) -> Ordering {
        unicode::canonical_cmp(&self.0, &other.0)
    }
}
impl Hash for StringKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        unicode::canonical_hash(&self.0, state)
    }
}
impl std::fmt::Display for StringKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}
impl std::fmt::Debug for StringKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.0, f)
    }
}
impl StrPiece for StringKey {
    fn with_str<R>(&self, f: impl FnOnce(&str) -> R) -> R {
        f(&self.0)
    }
}
impl Text for StringKey {}
impl AsRef<str> for StringKey {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
