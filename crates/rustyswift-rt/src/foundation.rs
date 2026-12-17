//! A Foundation-style subset for strings (#278), without a Foundation dependency:
//! [`CharacterSet`], `trimmingCharacters(in:)`, `components(separatedBy:)` with a set,
//! `capitalized`, `padding(toLength:withPad:startingAt:)`, `range(of:)` and
//! `String(format:)` ([`ts_format`]).
//!
//! Lengths and offsets count `Character`s, like the rest of the runtime (Foundation counts
//! UTF-16 code units). A `Character` is in a set when every Unicode scalar of it is.
//!
//! Deprecated (#427): Rust std is the library. Each item names its std (or core Swift)
//! replacement in its `#[deprecated]` note, which rustc shows at every use; see
//! `docs/design/proposals/rust-std-library.md`.
#![allow(deprecated)]

use crate::character::Character;
use crate::string::StrPiece;

const WHITESPACE: u16 = 1;
const NEWLINE: u16 = 1 << 1;
const DIGIT: u16 = 1 << 2;
const LETTER: u16 = 1 << 3;
const PUNCTUATION: u16 = 1 << 4;
const SYMBOL: u16 = 1 << 5;
const UPPERCASE: u16 = 1 << 6;
const LOWERCASE: u16 = 1 << 7;
const CONTROL: u16 = 1 << 8;

/// Foundation's `CharacterSet`: a set of Unicode scalars, described by classes
/// (`.whitespaces`, `.letters`, …), listed scalars (`CharacterSet(charactersIn:)`), unions
/// and an inversion.
#[deprecated(note = "test each `Unicode.Scalar` with Rust's methods instead: `std.primitive.char.is_whitespace`, `is_numeric`, `is_alphabetic`, `is_alphanumeric`, or a `[Unicode.Scalar]` list's `as_slice()`")]
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct CharacterSet {
    classes: u16,
    chars: Vec<char>,
    others: Vec<CharacterSet>,
    inverted: bool,
}

#[allow(non_upper_case_globals)]
impl CharacterSet {
    const fn of(classes: u16) -> Self {
        CharacterSet { classes, chars: Vec::new(), others: Vec::new(), inverted: false }
    }
    /// Spaces and tabs (Unicode category Zs, and U+0009).
    pub const whitespaces: CharacterSet = Self::of(WHITESPACE);
    /// U+000A–U+000D, U+0085, U+2028 and U+2029.
    pub const newlines: CharacterSet = Self::of(NEWLINE);
    pub const whitespacesAndNewlines: CharacterSet = Self::of(WHITESPACE | NEWLINE);
    /// Unicode decimal digits.
    pub const decimalDigits: CharacterSet = Self::of(DIGIT);
    /// Unicode alphabetic scalars.
    pub const letters: CharacterSet = Self::of(LETTER);
    pub const uppercaseLetters: CharacterSet = Self::of(UPPERCASE);
    pub const lowercaseLetters: CharacterSet = Self::of(LOWERCASE);
    pub const alphanumerics: CharacterSet = Self::of(LETTER | DIGIT);
    /// Unicode punctuation (category P).
    pub const punctuationCharacters: CharacterSet = Self::of(PUNCTUATION);
    /// Unicode symbols (category S) in ASCII and Latin-1: `$+<=>^`|~` and the like.
    pub const symbols: CharacterSet = Self::of(SYMBOL);
    pub const controlCharacters: CharacterSet = Self::of(CONTROL);

    /// `CharacterSet(charactersIn: "abc")`
    pub fn init__charactersIn<P: StrPiece>(s: P) -> Self {
        s.with_str(|s| CharacterSet { chars: s.chars().collect(), ..Self::of(0) })
    }

    /// `set.contains(scalar)`: a scalar, or a one-scalar string.
    pub fn ts_contains<P: StrPiece>(&self, p: P) -> bool {
        p.with_str(|s| {
            let mut cs = s.chars();
            matches!((cs.next(), cs.next()), (Some(c), None) if self.has(c))
        })
    }

    /// `set.inverted`
    pub fn inverted(&self) -> CharacterSet {
        CharacterSet { inverted: !self.inverted, ..self.clone() }
    }

    /// `a.union(b)`
    pub fn ts_union<S: std::borrow::Borrow<CharacterSet>>(&self, other: S) -> CharacterSet {
        CharacterSet { others: vec![self.clone(), other.borrow().clone()], ..Self::of(0) }
    }

    /// Whether the scalar `c` is in the set.
    pub fn has(&self, c: char) -> bool {
        let found = classes_of(c) & self.classes != 0 || self.chars.contains(&c) || self.others.iter().any(|o| o.has(c));
        found != self.inverted
    }

    /// Whether every scalar of `s` is in the set (and `s` is not empty).
    fn has_all(&self, s: &str) -> bool {
        !s.is_empty() && s.chars().all(|c| self.has(c))
    }
}

fn is_ascii_symbol(c: char) -> bool {
    matches!(c, '$' | '+' | '<' | '=' | '>' | '^' | '`' | '|' | '~')
}

fn classes_of(c: char) -> u16 {
    let mut k = 0;
    if c == '\t' || c == ' ' || c == '\u{a0}' || c == '\u{1680}' || ('\u{2000}'..='\u{200a}').contains(&c) || matches!(c, '\u{202f}' | '\u{205f}' | '\u{3000}') {
        k |= WHITESPACE;
    }
    if ('\n'..='\r').contains(&c) || matches!(c, '\u{85}' | '\u{2028}' | '\u{2029}') {
        k |= NEWLINE;
    }
    if c.is_ascii_digit() || is_decimal_digit(c) {
        k |= DIGIT;
    }
    if c.is_alphabetic() {
        k |= LETTER;
    }
    if c.is_uppercase() {
        k |= UPPERCASE;
    }
    if c.is_lowercase() {
        k |= LOWERCASE;
    }
    if c.is_control() {
        k |= CONTROL;
    }
    if c.is_ascii_punctuation() && !is_ascii_symbol(c)
        || matches!(c, '\u{a1}' | '\u{a7}' | '\u{ab}' | '\u{b6}' | '\u{b7}' | '\u{bb}' | '\u{bf}')
        || ('\u{2010}'..='\u{2027}').contains(&c)
        || ('\u{2030}'..='\u{205e}').contains(&c) && !matches!(c, '\u{2044}' | '\u{2052}')
        || ('\u{3001}'..='\u{3003}').contains(&c)
        || ('\u{3008}'..='\u{3011}').contains(&c)
    {
        k |= PUNCTUATION;
    }
    if is_ascii_symbol(c) || matches!(c, '\u{a2}'..='\u{a6}' | '\u{a8}' | '\u{a9}' | '\u{ac}' | '\u{ae}'..='\u{b1}' | '\u{b4}' | '\u{d7}' | '\u{f7}') {
        k |= SYMBOL;
    }
    k
}

/// Decimal digits outside ASCII: the scalar starts a run of ten digits (category Nd) in one of
/// the common scripts.
fn is_decimal_digit(c: char) -> bool {
    const ZEROS: &[u32] = &[
        0x660, 0x6f0, 0x7c0, 0x966, 0x9e6, 0xa66, 0xae6, 0xb66, 0xbe6, 0xc66, 0xce6, 0xd66, 0xe50, 0xed0, 0xf20,
        0x1040, 0x17e0, 0x1810, 0xff10,
    ];
    let u = c as u32;
    ZEROS.iter().any(|z| (*z..z + 10).contains(&u))
}

/// What `components(separatedBy:)` splits on: a string, or each `Character` of a set.
pub trait Separator {
    fn split_text(&self, hay: &str) -> Vec<String>;
}
impl<P: StrPiece> Separator for P {
    fn split_text(&self, hay: &str) -> Vec<String> {
        self.with_str(|sep| crate::string::split_pieces(hay, sep))
    }
}
impl Separator for CharacterSet {
    fn split_text(&self, hay: &str) -> Vec<String> {
        let mut out = vec![String::new()];
        for g in crate::unicode::Graphemes::new(hay) {
            if self.has_all(g) {
                out.push(String::new());
            } else {
                out.last_mut().unwrap().push_str(g);
            }
        }
        out
    }
}

/// Foundation's `String` methods.
pub trait FoundationString {
    /// `s.trimmingCharacters(in: .whitespaces)`
    #[deprecated(note = "use Rust's `trim()`, or `trim_matches(_:)` with a `Unicode.Scalar` test such as `std.primitive.char.is_whitespace`")]
    fn trimmingCharacters__in<S: std::borrow::Borrow<CharacterSet>>(&self, set: S) -> String;
    /// `s.capitalized`: each word's first letter uppercased, the rest lowercased
    #[deprecated(note = "uppercase each word's first letter with `prefix(1).uppercased()` and `dropFirst().lowercased()` (Rust's `to_uppercase()` and `to_lowercase()`)")]
    fn capitalized(&self) -> String;
    /// `s.padding(toLength: 8, withPad: ".", startingAt: 0)`
    #[deprecated(note = "use a format spec: `\"\\(s, format: \"<8\")\"` pads to 8 (`>8` on the left); `prefix(_:)` truncates")]
    fn padding__toLength_withPad_startingAt<P: StrPiece>(&self, n: i64, pad: P, start: i64) -> String;
    /// `s.range(of: "ll")`: `nil` when not found (or when the text searched for is empty)
    #[deprecated(note = "use `firstRange(of:)`, or Rust's `find(_:)` for a byte offset")]
    fn range__of<P: StrPiece>(&self, p: P) -> Option<std::ops::Range<i64>>;
}

impl FoundationString for str {
    fn trimmingCharacters__in<S: std::borrow::Borrow<CharacterSet>>(&self, set: S) -> String {
        let set = set.borrow();
        let gs: Vec<&str> = crate::unicode::Graphemes::new(self).collect();
        let a = gs.iter().position(|g| !set.has_all(g)).unwrap_or(gs.len());
        let b = gs.iter().rposition(|g| !set.has_all(g)).map_or(a, |b| b + 1);
        gs[a..b.max(a)].concat()
    }
    fn capitalized(&self) -> String {
        let mut out = String::with_capacity(self.len());
        let mut start = true;
        for c in self.chars() {
            if start {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            start = !c.is_alphanumeric() && !is_combining(c) && c != '\'' && c != '\u{2019}';
        }
        out
    }
    #[track_caller]
    fn padding__toLength_withPad_startingAt<P: StrPiece>(&self, n: i64, pad: P, start: i64) -> String {
        let n = crate::util::count(n, "pad");
        let gs: Vec<&str> = crate::unicode::Graphemes::new(self).collect();
        if gs.len() >= n {
            return gs[..n].concat();
        }
        pad.with_str(|pad| {
            let ps: Vec<&str> = crate::unicode::Graphemes::new(pad).collect();
            if ps.is_empty() {
                panic!("Fatal error: padding(toLength:withPad:startingAt:) needs a non-empty pad");
            }
            let start = crate::util::count(start, "pad");
            if start >= ps.len() {
                panic!("Fatal error: padding(toLength:withPad:startingAt:) start index {start} is out of the pad's range");
            }
            let mut out = gs.concat();
            for i in 0..n - gs.len() {
                out.push_str(ps[(start + i) % ps.len()]);
            }
            out
        })
    }
    fn range__of<P: StrPiece>(&self, p: P) -> Option<std::ops::Range<i64>> {
        if p.with_str(str::is_empty) {
            return None;
        }
        crate::string::SwiftString::firstRange__of(self, p)
    }
}

fn is_combining(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c) || ('\u{1ab0}'..='\u{1aff}').contains(&c) || ('\u{20d0}'..='\u{20ff}').contains(&c)
}

/// One `String(format:)` argument.
#[derive(Clone, Debug)]
pub enum FormatArg {
    Int(i64),
    UInt(u64),
    Float(f64),
    Text(String),
}

/// A value `String(format:)` accepts.
pub trait ToFormatArg {
    fn to_format_arg(&self) -> FormatArg;
}
macro_rules! format_ints {
    ($($t:ty),*) => {$(impl ToFormatArg for $t { fn to_format_arg(&self) -> FormatArg { FormatArg::Int(*self as i64) } })*};
}
format_ints!(i8, i16, i32, i64, isize, u8, u16, u32);
impl ToFormatArg for u64 {
    fn to_format_arg(&self) -> FormatArg {
        FormatArg::UInt(*self)
    }
}
impl ToFormatArg for usize {
    fn to_format_arg(&self) -> FormatArg {
        FormatArg::UInt(*self as u64)
    }
}
impl ToFormatArg for f64 {
    fn to_format_arg(&self) -> FormatArg {
        FormatArg::Float(*self)
    }
}
impl ToFormatArg for f32 {
    fn to_format_arg(&self) -> FormatArg {
        FormatArg::Float(*self as f64)
    }
}
impl ToFormatArg for bool {
    fn to_format_arg(&self) -> FormatArg {
        FormatArg::Int(*self as i64)
    }
}
impl ToFormatArg for str {
    fn to_format_arg(&self) -> FormatArg {
        FormatArg::Text(self.to_string())
    }
}
impl ToFormatArg for String {
    fn to_format_arg(&self) -> FormatArg {
        FormatArg::Text(self.clone())
    }
}
impl ToFormatArg for Character {
    fn to_format_arg(&self) -> FormatArg {
        FormatArg::Text(self.as_str().to_string())
    }
}
impl ToFormatArg for char {
    fn to_format_arg(&self) -> FormatArg {
        FormatArg::Text(self.to_string())
    }
}
impl<T: ToFormatArg + ?Sized> ToFormatArg for &T {
    fn to_format_arg(&self) -> FormatArg {
        (**self).to_format_arg()
    }
}

/// `x` as a `String(format:)` argument.
pub fn ts_format_arg<T: ToFormatArg + ?Sized>(x: &T) -> FormatArg {
    x.to_format_arg()
}

/// `String(format: f, args…)`: the conversions `%d %i %u %ld %lld %x %X %o %f %F %e %E %g %G %s
/// %@ %c %%`, with the flags `- + 0 space #`, a width and a precision (`%5.2f`, `%-8s`, `%04d`).
/// Positional arguments (`%1$d`) and `*` widths are not supported. A conversion whose argument is
/// missing or of the wrong kind is a runtime error, where Foundation's behavior is undefined.
#[deprecated(note = "use a format spec in the interpolation, `\"\\(x, format: \".2\")\"`, or `String(x, format: \">8.2\")` (Rust's format spec)")]
#[track_caller]
pub fn ts_format<P: StrPiece>(f: P, args: &[FormatArg]) -> String {
    f.with_str(|f| format_with(f, args))
}

#[track_caller]
fn format_with(f: &str, args: &[FormatArg]) -> String {
    let mut out = String::new();
    let mut next = args.iter();
    let mut cs = f.chars().peekable();
    while let Some(c) = cs.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let (mut left, mut plus, mut zero, mut space, mut alt) = (false, false, false, false, false);
        while let Some(&c) = cs.peek() {
            match c {
                '-' => left = true,
                '+' => plus = true,
                '0' => zero = true,
                ' ' => space = true,
                '#' => alt = true,
                _ => break,
            }
            cs.next();
        }
        let mut width = 0usize;
        while let Some(d) = cs.peek().and_then(|c| c.to_digit(10)) {
            width = width * 10 + d as usize;
            cs.next();
        }
        let mut precision = None;
        if cs.peek() == Some(&'.') {
            cs.next();
            let mut p = 0usize;
            while let Some(d) = cs.peek().and_then(|c| c.to_digit(10)) {
                p = p * 10 + d as usize;
                cs.next();
            }
            precision = Some(p);
        }
        // length modifiers change nothing: every integer argument is 64-bit here
        while matches!(cs.peek(), Some('l' | 'h' | 'q' | 'z' | 't' | 'j' | 'L')) {
            cs.next();
        }
        let Some(conv) = cs.next() else {
            panic!("Fatal error: String(format:): the format ends inside a conversion");
        };
        if conv == '%' {
            out.push('%');
            continue;
        }
        let Some(arg) = next.next() else {
            panic!("Fatal error: String(format:): no argument for `%{conv}`");
        };
        let int = |a: &FormatArg| -> i128 {
            match a {
                FormatArg::Int(i) => *i as i128,
                FormatArg::UInt(u) => *u as i128,
                FormatArg::Float(_) | FormatArg::Text(_) => panic!("Fatal error: String(format:): `%{conv}` needs an integer argument"),
            }
        };
        let float = |a: &FormatArg| -> f64 {
            match a {
                FormatArg::Float(x) => *x,
                FormatArg::Int(i) => *i as f64,
                FormatArg::UInt(u) => *u as f64,
                FormatArg::Text(_) => panic!("Fatal error: String(format:): `%{conv}` needs a number argument"),
            }
        };
        let sign = |neg: bool| if neg { "-" } else if plus { "+" } else if space { " " } else { "" };
        let (prefix, body): (String, String) = match conv {
            'd' | 'i' => {
                let v = int(arg);
                let digits = v.unsigned_abs().to_string();
                (sign(v < 0).into(), precision.map_or(digits.clone(), |p| format!("{digits:0>p$}")))
            }
            'u' => (String::new(), (int(arg) as u64).to_string()),
            'x' | 'X' | 'o' => {
                let v = int(arg) as u64;
                let body = match conv {
                    'x' => format!("{v:x}"),
                    'X' => format!("{v:X}"),
                    _ => format!("{v:o}"),
                };
                let pre = match (alt && v != 0, conv) {
                    (true, 'x') => "0x",
                    (true, 'X') => "0X",
                    (true, _) => "0",
                    _ => "",
                };
                (pre.into(), precision.map_or(body.clone(), |p| format!("{body:0>p$}")))
            }
            'f' | 'F' | 'e' | 'E' | 'g' | 'G' => {
                let v = float(arg);
                let p = precision.unwrap_or(6);
                let body = if v.is_nan() {
                    "nan".into()
                } else if v.is_infinite() {
                    "inf".into()
                } else {
                    match conv {
                        'f' | 'F' => format!("{:.p$}", v.abs()),
                        'e' | 'E' => c_exp(v.abs(), p),
                        _ => c_general(v.abs(), p, alt),
                    }
                };
                let body = if conv.is_ascii_uppercase() { body.to_uppercase() } else { body };
                (sign(v.is_sign_negative() && !v.is_nan()).into(), body)
            }
            's' | '@' | 'c' => {
                let s = match arg {
                    FormatArg::Text(s) => s.clone(),
                    FormatArg::Int(i) if conv == 'c' => char::from_u32(*i as u32).map(String::from).unwrap_or_default(),
                    FormatArg::Int(i) => i.to_string(),
                    FormatArg::UInt(u) => u.to_string(),
                    FormatArg::Float(x) => x.to_string(),
                };
                let s = match precision {
                    Some(p) => s.chars().take(p).collect(),
                    None => s,
                };
                (String::new(), s)
            }
            c => panic!("Fatal error: String(format:): `%{c}` is not supported"),
        };
        let len = prefix.chars().count() + body.chars().count();
        let pad = width.saturating_sub(len);
        let numeric = !matches!(conv, 's' | '@' | 'c');
        if left {
            out.push_str(&prefix);
            out.push_str(&body);
            out.extend(std::iter::repeat_n(' ', pad));
        } else if zero && numeric && !(precision.is_some() && matches!(conv, 'd' | 'i' | 'u' | 'x' | 'X' | 'o')) {
            out.push_str(&prefix);
            out.extend(std::iter::repeat_n('0', pad));
            out.push_str(&body);
        } else {
            out.extend(std::iter::repeat_n(' ', pad));
            out.push_str(&prefix);
            out.push_str(&body);
        }
    }
    out
}

/// C's `%e`: `1.500000e+00`
fn c_exp(v: f64, p: usize) -> String {
    let s = format!("{v:.p$e}");
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let e: i32 = e.parse().unwrap_or(0);
    format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
}

/// C's `%g`: the shorter of `%e` and `%f` for `p` significant digits, without trailing zeros.
fn c_general(v: f64, p: usize, alt: bool) -> String {
    let p = p.max(1);
    let exp = if v == 0.0 { 0 } else { v.abs().log10().floor() as i32 };
    let s = if exp < -4 || exp >= p as i32 { c_exp(v, p - 1) } else { format!("{v:.*}", (p as i32 - 1 - exp).max(0) as usize) };
    if alt {
        return s;
    }
    match s.split_once('e') {
        Some((m, e)) => format!("{}e{e}", trim_zeros(m)),
        None => trim_zeros(&s).to_string(),
    }
}

fn trim_zeros(s: &str) -> &str {
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(f: &str, args: &[FormatArg]) -> String {
        ts_format(f, args)
    }

    #[test]
    fn formats() {
        use FormatArg::*;
        assert_eq!(fmt("%d|%5d|%-5d|%05d|%+d", &[Int(3), Int(42), Int(42), Int(-42), Int(7)]), "3|   42|42   |-0042|+7");
        assert_eq!(fmt("%.2f|%8.3f|%f|%.0f", &[Float(1.5), Float(-3.14159), Float(2.0), Float(2.5)]), "1.50|  -3.142|2.000000|2");
        assert_eq!(fmt("%x|%X|%#x|%04x|%o", &[Int(255), Int(255), Int(255), Int(10), Int(8)]), "ff|FF|0xff|000a|10");
        assert_eq!(fmt("%s|%-4s|%4s|%.2s|%@|%%", &[Text("a".into()), Text("b".into()), Text("c".into()), Text("xyz".into()), Text("o".into())]), "a|b   |   c|xy|o|%");
        assert_eq!(fmt("%e|%g|%g|%g", &[Float(1500.0), Float(0.0001), Float(123456789.0), Float(2.5)]), "1.500000e+03|0.0001|1.23457e+08|2.5");
        assert_eq!(fmt("%ld %lld", &[Int(1), Int(2)]), "1 2");
    }

    #[test]
    fn sets() {
        let ws = CharacterSet::whitespacesAndNewlines;
        assert_eq!("  hi there \n".trimmingCharacters__in(&ws), "hi there");
        assert_eq!("   ".trimmingCharacters__in(&ws), "");
        assert_eq!(CharacterSet::decimalDigits.split_text("a1b22c"), vec!["a", "b", "", "c"]);
        assert!(CharacterSet::letters.ts_contains('é'));
        assert!(!CharacterSet::letters.ts_contains('1'));
        assert!(CharacterSet::decimalDigits.ts_contains("٣"));
        assert!(CharacterSet::punctuationCharacters.ts_contains(','));
        assert!(!CharacterSet::punctuationCharacters.ts_contains('+'));
        assert!(CharacterSet::symbols.ts_contains('+'));
        let set = CharacterSet::init__charactersIn("xy").ts_union(CharacterSet::decimalDigits);
        assert!(set.ts_contains('y') && set.ts_contains('5') && !set.ts_contains('z'));
        assert!(set.inverted().ts_contains('z'));
    }

    #[test]
    fn strings() {
        assert_eq!("hello wORLD-foo bar's".capitalized(), "Hello World-Foo Bar's");
        assert_eq!("ab".padding__toLength_withPad_startingAt(5, ".-", 0), "ab.-.");
        assert_eq!("abcdef".padding__toLength_withPad_startingAt(3, ".", 0), "abc");
        assert_eq!("ab".padding__toLength_withPad_startingAt(4, "xyz", 1), "abyz");
        assert_eq!("hello".range__of("ll"), Some(2..4));
        assert_eq!("hello".range__of(""), None);
    }
}
