//! Swift `Character`: one extended grapheme cluster.
//!
//! [`Character`] is a small `Copy` value. A cluster of up to
//! [`Character::INLINE_CAPACITY`] UTF-8 bytes (every single scalar, flags,
//! skin-tone emoji, most ZWJ sequences, letters with several accents) is stored
//! inline; a longer one is interned once per process in a global table and
//! referenced as `&'static str`. Like Swift, equality, ordering and hashing
//! use canonical equivalence: `Character("é") == Character("e\u{301}")`.
//!
//! The Swift `Character` properties (`isLetter`, `asciiValue`, …) are
//! [`SwiftCharacter`], implemented for both [`Character`] and `char`, so the
//! older `Character` → `char` lowering keeps working.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{LazyLock, Mutex};

use crate::unicode;

/// Swift `Character`: one extended grapheme cluster (see the module docs).
#[derive(Clone, Copy)]
pub struct Character(Repr);

#[derive(Clone, Copy)]
enum Repr {
    /// UTF-8 bytes of one grapheme cluster; `buf[..len]` is always valid UTF-8.
    Inline { len: u8, buf: [u8; Character::INLINE_CAPACITY] },
    /// A cluster longer than the inline capacity, interned for the process lifetime.
    Interned(&'static str),
}

static INTERNED: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

impl Character {
    /// Clusters up to this many UTF-8 bytes are stored inline (the type is 24 bytes).
    pub const INLINE_CAPACITY: usize = 22;

    /// A `Character` from one Unicode scalar (a `'x'` literal). Usable in `const`.
    pub const fn from_char(c: char) -> Character {
        let mut buf = [0u8; Self::INLINE_CAPACITY];
        let u = c as u32;
        let len = c.len_utf8();
        match len {
            1 => buf[0] = u as u8,
            2 => {
                buf[0] = 0xC0 | (u >> 6) as u8;
                buf[1] = 0x80 | (u & 0x3F) as u8;
            }
            3 => {
                buf[0] = 0xE0 | (u >> 12) as u8;
                buf[1] = 0x80 | ((u >> 6) & 0x3F) as u8;
                buf[2] = 0x80 | (u & 0x3F) as u8;
            }
            _ => {
                buf[0] = 0xF0 | (u >> 18) as u8;
                buf[1] = 0x80 | ((u >> 12) & 0x3F) as u8;
                buf[2] = 0x80 | ((u >> 6) & 0x3F) as u8;
                buf[3] = 0x80 | (u & 0x3F) as u8;
            }
        }
        Character(Repr::Inline { len: len as u8, buf })
    }

    /// Swift `Character(_: String)`: traps unless `s` is exactly one grapheme cluster.
    #[track_caller]
    pub fn new(s: &str) -> Character {
        if s.is_empty() {
            panic!("Fatal error: Can't form a Character from an empty String");
        }
        if !unicode::is_single_grapheme(s) {
            panic!(
                "Fatal error: Can't form a Character from a String containing more than one extended grapheme cluster"
            );
        }
        Character::from_cluster(s)
    }

    /// `Some` when `s` is exactly one grapheme cluster.
    pub fn try_new(s: &str) -> Option<Character> {
        unicode::is_single_grapheme(s).then(|| Character::from_cluster(s))
    }

    /// Wraps a string already known to be one grapheme cluster.
    #[inline]
    pub(crate) fn from_cluster(s: &str) -> Character {
        debug_assert!(unicode::is_single_grapheme(s));
        if s.len() <= Self::INLINE_CAPACITY {
            let mut buf = [0u8; Self::INLINE_CAPACITY];
            buf[..s.len()].copy_from_slice(s.as_bytes());
            return Character(Repr::Inline { len: s.len() as u8, buf });
        }
        let mut set = INTERNED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&k) = set.get(s) {
            return Character(Repr::Interned(k));
        }
        let k: &'static str = Box::leak(s.to_owned().into_boxed_str());
        set.insert(k);
        Character(Repr::Interned(k))
    }

    /// The cluster as a string slice.
    #[inline]
    pub fn as_str(&self) -> &str {
        match &self.0 {
            Repr::Inline { len, buf } => {
                // SAFETY: `buf[..len]` is always copied from a `&str` or encoded from a `char`.
                unsafe { std::str::from_utf8_unchecked(&buf[..*len as usize]) }
            }
            Repr::Interned(s) => s,
        }
    }

    /// The only scalar, if this cluster is a single Unicode scalar.
    #[inline]
    pub fn as_char(&self) -> Option<char> {
        let mut cs = self.as_str().chars();
        match (cs.next(), cs.next()) {
            (Some(c), None) => Some(c),
            _ => None,
        }
    }

    /// The first scalar (a cluster is never empty).
    #[inline]
    pub fn first_scalar(&self) -> char {
        self.as_str().chars().next().unwrap_or('\0')
    }

    /// Swift `unicodeScalars` (as an Array).
    pub fn unicodeScalars(&self) -> Vec<char> {
        self.as_str().chars().collect()
    }

    /// Swift `utf8` (as an Array of bytes).
    pub fn utf8(&self) -> Vec<u8> {
        self.as_str().as_bytes().to_vec()
    }

    /// Swift `utf16` (as an Array of code units).
    pub fn utf16(&self) -> Vec<u16> {
        self.as_str().encode_utf16().collect()
    }

    /// Swift `debugDescription`: quoted, with quotes, backslashes and
    /// control characters escaped (combining marks are kept, as in Swift).
    pub fn debugDescription(&self) -> String {
        let mut out = String::from("\"");
        for c in self.as_str().chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '\0' => out.push_str("\\0"),
                c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }
}

impl Default for Character {
    fn default() -> Self {
        Character::from_char(' ')
    }
}

impl From<char> for Character {
    fn from(c: char) -> Self {
        Character::from_char(c)
    }
}
impl From<&Character> for Character {
    fn from(c: &Character) -> Self {
        *c
    }
}
impl From<&char> for Character {
    fn from(c: &char) -> Self {
        Character::from_char(*c)
    }
}
impl From<&str> for Character {
    /// Traps unless `s` is exactly one grapheme cluster (Swift `Character(s)`).
    #[track_caller]
    fn from(s: &str) -> Self {
        Character::new(s)
    }
}
impl From<String> for Character {
    #[track_caller]
    fn from(s: String) -> Self {
        Character::new(&s)
    }
}
impl From<&String> for Character {
    #[track_caller]
    fn from(s: &String) -> Self {
        Character::new(s)
    }
}
impl From<Character> for String {
    fn from(c: Character) -> Self {
        c.as_str().to_string()
    }
}
impl FromIterator<Character> for String {
    fn from_iter<I: IntoIterator<Item = Character>>(iter: I) -> Self {
        let mut s = String::new();
        s.extend(iter);
        s
    }
}
impl<'a> FromIterator<&'a Character> for String {
    fn from_iter<I: IntoIterator<Item = &'a Character>>(iter: I) -> Self {
        iter.into_iter().copied().collect()
    }
}
impl Extend<Character> for String {
    fn extend<I: IntoIterator<Item = Character>>(&mut self, iter: I) {
        for c in iter {
            self.push_str(c.as_str());
        }
    }
}
impl<'a> Extend<&'a Character> for String {
    fn extend<I: IntoIterator<Item = &'a Character>>(&mut self, iter: I) {
        self.extend(iter.into_iter().copied())
    }
}

impl fmt::Display for Character {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self.as_str())
    }
}
impl fmt::Debug for Character {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

// Canonical equivalence: equality, order and hash all go through NFC.
impl PartialEq for Character {
    #[inline]
    fn eq(&self, other: &Character) -> bool {
        unicode::canonical_eq(self.as_str(), other.as_str())
    }
}
impl Eq for Character {}
impl PartialOrd for Character {
    fn partial_cmp(&self, other: &Character) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Character {
    fn cmp(&self, other: &Character) -> Ordering {
        unicode::canonical_cmp(self.as_str(), other.as_str())
    }
}
impl Hash for Character {
    fn hash<H: Hasher>(&self, state: &mut H) {
        unicode::canonical_hash(self.as_str(), state)
    }
}

// Mixed comparisons with `char` and strings, so code written against the
// `char` lowering, and `c == "x"` with a String literal, keep working.
macro_rules! text_cmp {
    ($($t:ty),*) => {$(
        impl PartialEq<$t> for Character {
            #[inline]
            fn eq(&self, other: &$t) -> bool {
                crate::string::StrPiece::with_str(other, |o| unicode::canonical_eq(self.as_str(), o))
            }
        }
        impl PartialEq<Character> for $t {
            #[inline]
            fn eq(&self, other: &Character) -> bool {
                other == self
            }
        }
        impl PartialOrd<$t> for Character {
            fn partial_cmp(&self, other: &$t) -> Option<Ordering> {
                Some(crate::string::StrPiece::with_str(other, |o| unicode::canonical_cmp(self.as_str(), o)))
            }
        }
        impl PartialOrd<Character> for $t {
            fn partial_cmp(&self, other: &Character) -> Option<Ordering> {
                other.partial_cmp(self).map(Ordering::reverse)
            }
        }
    )*};
}
text_cmp!(char, str, &str, String);

/// Swift `Character` properties. Implemented for [`Character`] and for
/// `char` (the scalar-only `Character` of the older lowering).
pub trait SwiftCharacter {
    /// Swift `isNumber`.
    fn isNumber(&self) -> bool;
    /// Swift `isLetter`.
    fn isLetter(&self) -> bool;
    /// Swift `isWhitespace`.
    fn isWhitespace(&self) -> bool;
    /// Swift `isNewline`.
    fn isNewline(&self) -> bool;
    /// Swift `isUppercase`.
    fn isUppercase(&self) -> bool;
    /// Swift `isLowercase`.
    fn isLowercase(&self) -> bool;
    /// Swift `isPunctuation`.
    fn isPunctuation(&self) -> bool;
    /// Swift `isASCII`.
    fn isASCII(&self) -> bool;
    /// Swift `isHexDigit`.
    fn isHexDigit(&self) -> bool;
    /// Swift `asciiValue` (`UInt8?`).
    fn asciiValue(&self) -> Option<u8>;
    /// Swift `wholeNumberValue` (`Int?`): the scalar's Unicode numeric value when it is whole.
    fn wholeNumberValue(&self) -> Option<i64>;
    /// Swift `hexDigitValue` (`Int?`).
    fn hexDigitValue(&self) -> Option<i64>;
    /// Swift `uppercased()` (a `String`, because some characters expand).
    fn uppercased(&self) -> String;
    /// Swift `lowercased()`.
    fn lowercased(&self) -> String;
}

impl SwiftCharacter for char {
    fn isNumber(&self) -> bool {
        self.is_numeric()
    }
    fn isLetter(&self) -> bool {
        self.is_alphabetic()
    }
    fn isWhitespace(&self) -> bool {
        self.is_whitespace()
    }
    fn isNewline(&self) -> bool {
        matches!(self, '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}')
    }
    fn isUppercase(&self) -> bool {
        self.is_uppercase()
    }
    fn isLowercase(&self) -> bool {
        self.is_lowercase()
    }
    fn isPunctuation(&self) -> bool {
        self.is_ascii_punctuation()
    }
    fn isASCII(&self) -> bool {
        self.is_ascii()
    }
    fn isHexDigit(&self) -> bool {
        self.is_ascii_hexdigit()
    }
    fn asciiValue(&self) -> Option<u8> {
        self.is_ascii().then_some(*self as u8)
    }
    #[inline]
    fn wholeNumberValue(&self) -> Option<i64> {
        crate::unicode::whole_number_value(*self)
    }
    fn hexDigitValue(&self) -> Option<i64> {
        self.to_digit(16).map(i64::from)
    }
    fn uppercased(&self) -> String {
        self.to_uppercase().collect()
    }
    fn lowercased(&self) -> String {
        self.to_lowercase().collect()
    }
}

/// Multi-scalar clusters follow Swift: most classification looks at the
/// first scalar (`"e\u{301}"` is a letter), `"\r\n"` is ASCII with
/// `asciiValue` 10, and numeric values need a single scalar.
impl SwiftCharacter for Character {
    #[inline]
    fn isNumber(&self) -> bool {
        self.first_scalar().isNumber()
    }
    #[inline]
    fn isLetter(&self) -> bool {
        self.first_scalar().isLetter()
    }
    #[inline]
    fn isWhitespace(&self) -> bool {
        self.first_scalar().isWhitespace()
    }
    #[inline]
    fn isNewline(&self) -> bool {
        self.first_scalar().isNewline()
    }
    fn isUppercase(&self) -> bool {
        match self.as_char() {
            Some(c) => c.is_uppercase(),
            None => {
                let s = self.as_str();
                s.to_uppercase() == s && s.to_lowercase() != s
            }
        }
    }
    fn isLowercase(&self) -> bool {
        match self.as_char() {
            Some(c) => c.is_lowercase(),
            None => {
                let s = self.as_str();
                s.to_lowercase() == s && s.to_uppercase() != s
            }
        }
    }
    fn isPunctuation(&self) -> bool {
        self.first_scalar().isPunctuation()
    }
    fn isASCII(&self) -> bool {
        self.asciiValue().is_some()
    }
    fn isHexDigit(&self) -> bool {
        self.hexDigitValue().is_some()
    }
    fn asciiValue(&self) -> Option<u8> {
        match self.as_str() {
            "\r\n" => Some(b'\n'),
            s if s.len() == 1 => Some(s.as_bytes()[0]),
            _ => None,
        }
    }
    #[inline]
    fn wholeNumberValue(&self) -> Option<i64> {
        self.as_char().and_then(|c| c.wholeNumberValue())
    }
    fn hexDigitValue(&self) -> Option<i64> {
        self.as_char().and_then(|c| c.hexDigitValue())
    }
    fn uppercased(&self) -> String {
        self.as_str().to_uppercase()
    }
    fn lowercased(&self) -> String {
        self.as_str().to_lowercase()
    }
}

/// Swift `Unicode.Scalar` is a Rust `char`; these are its members that
/// [`SwiftCharacter`] does not already give.
pub trait SwiftUnicodeScalar {
    /// Swift `value`: the scalar's code point.
    fn value(&self) -> u32;
}
impl SwiftUnicodeScalar for char {
    fn value(&self) -> u32 {
        *self as u32
    }
}

/// The argument of Swift `Unicode.Scalar(_:)`: a `UInt8` always is a scalar,
/// a wider integer may not be (the initializer is failable).
pub trait UnicodeScalarInit {
    /// `char` or `Option<char>`.
    type Out;
    /// The scalar for this value.
    fn ts_unicode_scalar(self) -> Self::Out;
}
impl UnicodeScalarInit for u8 {
    type Out = char;
    fn ts_unicode_scalar(self) -> char {
        char::from(self)
    }
}
impl UnicodeScalarInit for char {
    type Out = char;
    fn ts_unicode_scalar(self) -> char {
        self
    }
}
macro_rules! scalar_init_failable {
    ($($t:ty),*) => {$(
        impl UnicodeScalarInit for $t {
            type Out = Option<char>;
            fn ts_unicode_scalar(self) -> Option<char> {
                u32::try_from(self).ok().and_then(char::from_u32)
            }
        }
    )*};
}
scalar_init_failable!(u16, u32, u64, i64);

/// Swift `Unicode.Scalar(v)`.
pub fn ts_unicode_scalar<T: UnicodeScalarInit>(v: T) -> T::Out {
    v.ts_unicode_scalar()
}

/// A Swift predicate over `Character`s as a Rust `str` pattern (`FnMut(char) -> bool`):
/// `s.find { $0.isNumber }`, `s.trim_matches { $0 == "," }` (#427). Rust's `str` searches one
/// Unicode scalar at a time; each one is the `Character` the predicate sees. Taking the closure
/// through a bound lets rustc type its parameter.
#[inline(always)]
pub fn char_pattern<F: FnMut(Character) -> bool>(f: F) -> CharPattern<F> {
    CharPattern(f)
}

/// [`char_pattern`]'s predicate: a `FnMut(char) -> bool`, so a `str` pattern, and `Clone` when
/// the closure is (which `s.matches { … }.count()` needs).
#[derive(Clone, Copy)]
pub struct CharPattern<F>(F);

impl<F: FnMut(Character) -> bool> FnOnce<(char,)> for CharPattern<F> {
    type Output = bool;
    #[inline(always)]
    extern "rust-call" fn call_once(mut self, (c,): (char,)) -> bool {
        (self.0)(Character::from_char(c))
    }
}

impl<F: FnMut(Character) -> bool> FnMut<(char,)> for CharPattern<F> {
    #[inline(always)]
    extern "rust-call" fn call_mut(&mut self, (c,): (char,)) -> bool {
        (self.0)(Character::from_char(c))
    }
}
