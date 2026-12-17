//! Unicode algorithms behind Swift's `String` semantics:
//!
//! * extended grapheme cluster boundaries (UAX #29, the rules Swift's
//!   `Character` follows), and
//! * canonical normalization (UAX #15) to NFC, which defines Swift's string
//!   equality (canonical equivalence), ordering (NFC scalar values) and hashing.
//!
//! The data tables in `tables.rs` are vendored from crates.io crates (see that
//! file's header and `NOTICE`); the algorithms here are rustyswift's own.

mod numeric;
mod tables;

use std::borrow::Cow;
use std::cmp::Ordering;

use tables::grapheme::{GraphemeCat, GraphemeCat::*};
use tables::IsNormalized;

/// The Unicode version of the grapheme and normalization data.
pub const UNICODE_VERSION: (u8, u8, u8) = tables::UNICODE_VERSION;

// ───────────────────────────────────────────── text that needs no Unicode work

/// `true` when every scalar of `s` is below U+0300 and `s` has no `'\r'`.
///
/// Such text needs no Unicode tables: every scalar is its own grapheme
/// cluster (no scalar below U+0300 is Extend, ZWJ, SpacingMark, Prepend,
/// Regional_Indicator or Hangul, and only CR LF pairs up), and it is already
/// NFC (every such scalar has NFC_Quick_Check=Yes and combining class 0).
/// Both facts are checked against the tables by the unit tests. In UTF-8,
/// exactly the bytes `< 0xCC` encode scalars below U+0300.
#[inline]
pub fn is_trivial(s: &str) -> bool {
    s.bytes().all(|b| b < 0xCC && b != b'\r')
}

// ───────────────────────────────────────────── grapheme clusters

#[inline]
fn cat(c: char) -> GraphemeCat {
    tables::grapheme::grapheme_category(c).2
}

#[inline]
fn is_incb_linker(c: char) -> bool {
    tables::is_incb_linker(c)
}

/// `Indic_Conjunct_Break=Extend`: `[gcb=Extend gcb=ZWJ] - InCB=Linker - U+200C`
/// (no InCB=Consonant is Extend or ZWJ).
#[inline]
fn is_incb_extend(cat: GraphemeCat, c: char) -> bool {
    matches!(cat, GC_Extend | GC_ZWJ) && c != '\u{200C}' && !is_incb_linker(c)
}

/// The left context the pair rules need, carried across a scan.
#[derive(Clone, Copy)]
struct BreakState {
    prev: GraphemeCat,
    /// Regional indicators immediately before (GB12/GB13).
    ris: usize,
    /// GB11: the text ends with `ExtPict Extend*` (1) or `ExtPict Extend* ZWJ` (2).
    emoji: u8,
    /// GB9c: the text ends with `InCB=Linker InCB=Extend*`.
    linked: bool,
}

impl BreakState {
    /// The state after the first scalar `c` of a cluster that starts at
    /// `start` of `s` (a true boundary).
    fn starting(s: &str, start: usize, c: char) -> BreakState {
        // GB9c looks back over `InCB=Extend*` to an `InCB=Linker`, and a
        // linker need not join its predecessor (U+1CF5), so the context may
        // cross the boundary at `start`.
        let mut linked = false;
        for p in s[..start].chars().rev() {
            if is_incb_linker(p) {
                linked = true;
                break;
            }
            if !is_incb_extend(cat(p), p) {
                break;
            }
        }
        let mut st = BreakState { prev: GC_Any, ris: 0, emoji: 0, linked };
        st.push(c, cat(c));
        st
    }

    #[inline]
    fn push(&mut self, c: char, cat: GraphemeCat) {
        self.ris = if cat == GC_Regional_Indicator { self.ris + 1 } else { 0 };
        self.emoji = match (cat, self.emoji) {
            (GC_Extended_Pictographic, _) => 1,
            (GC_Extend, 1) => 1,
            (GC_ZWJ, 1) => 2,
            _ => 0,
        };
        if is_incb_linker(c) {
            self.linked = true;
        } else if !is_incb_extend(cat, c) {
            self.linked = false;
        }
        self.prev = cat;
    }

    /// Is there a boundary between the text so far and a scalar of category `next`?
    #[inline]
    fn breaks_before(&self, next: GraphemeCat) -> bool {
        match (self.prev, next) {
            (GC_CR, GC_LF) => false,                                       // GB3
            (GC_Control | GC_CR | GC_LF, _) => true,                       // GB4
            (_, GC_Control | GC_CR | GC_LF) => true,                       // GB5
            (GC_L, GC_L | GC_V | GC_LV | GC_LVT) => false,                 // GB6
            (GC_LV | GC_V, GC_V | GC_T) => false,                          // GB7
            (GC_LVT | GC_T, GC_T) => false,                                // GB8
            (_, GC_Extend | GC_ZWJ) => false,                              // GB9
            (_, GC_SpacingMark) => false,                                  // GB9a
            (GC_Prepend, _) => false,                                      // GB9b
            (_, GC_InCB_Consonant) => !self.linked,                        // GB9c
            (GC_ZWJ, GC_Extended_Pictographic) => self.emoji != 2,         // GB11
            (GC_Regional_Indicator, GC_Regional_Indicator) => self.ris % 2 == 0, // GB12, GB13
            _ => true,                                                     // GB999
        }
    }
}

/// The end of the grapheme cluster that starts at byte `start` of `s`.
/// `start` must be a cluster boundary below `s.len()`.
///
/// Fast path, inlined: a scalar below U+0300 (UTF-8 lead byte `< 0xCC`) followed by another one
/// is a cluster of its own, except CR LF. No scalar below U+0300 is Prepend, Extend, SpacingMark,
/// ZWJ, Regional_Indicator or Hangul (see [`is_trivial`]), and every rule that joins two scalars
/// or looks further back (GB9–GB13) needs one of those. So ASCII and Latin-1 text never reaches
/// the state machine.
#[inline]
pub fn next_boundary(s: &str, start: usize) -> usize {
    let b = s.as_bytes();
    debug_assert!(start < b.len());
    let c0 = b[start];
    let len0 = if c0 < 0x80 {
        1
    } else if c0 < 0xCC {
        2
    } else {
        return next_boundary_slow(s, start);
    };
    match b.get(start + len0) {
        None => start + len0,
        // `start + len0` is a scalar boundary, so `n` is a lead byte
        Some(&n) if n < 0xCC => {
            if c0 == b'\r' && n == b'\n' { start + 2 } else { start + len0 }
        }
        _ => next_boundary_slow(s, start),
    }
}

#[inline(never)]
fn next_boundary_slow(s: &str, start: usize) -> usize {
    let mut it = s[start..].char_indices();
    let (_, first) = it.next().expect("next_boundary at the end of the string");
    let mut st = BreakState::starting(s, start, first);
    for (i, c) in it {
        let k = cat(c);
        if st.breaks_before(k) {
            return start + i;
        }
        st.push(c, k);
    }
    s.len()
}

/// Is the position between scalars `a` and `b` always a cluster boundary,
/// whatever comes before `a`? Used to restart a forward scan from the middle.
/// Only GB9c, GB11 and GB12/13 look further back than `a`; the pairs they can
/// join are excluded, and every other pair is decided by the pair rules alone.
#[inline]
fn safe_boundary(a: char, b: char) -> bool {
    let (ka, kb) = (cat(a), cat(b));
    if (ka == GC_Regional_Indicator && kb == GC_Regional_Indicator)
        || (ka == GC_ZWJ && kb == GC_Extended_Pictographic)
        || (kb == GC_InCB_Consonant && (is_incb_linker(a) || is_incb_extend(ka, a)))
    {
        return false;
    }
    BreakState { prev: ka, ris: 0, emoji: 0, linked: false }.breaks_before(kb)
}

/// The start of the grapheme cluster that ends at byte `end` of `s`, given
/// that `floor` (≤ the answer) is a known cluster boundary.
pub fn prev_boundary(s: &str, floor: usize, end: usize) -> usize {
    debug_assert!(floor < end);
    let b = s.as_bytes();
    // ASCII fast path (mirror of `next_boundary`'s).
    if end - floor >= 2 && b[end - 1] < 0x80 && b[end - 2] < 0x80 {
        return if b[end - 2] == b'\r' && b[end - 1] == b'\n' { end - 2 } else { end - 1 };
    }
    // Find a restart point: a position at which a boundary is certain.
    let mut restart = floor;
    let mut after: Option<char> = None;
    for (i, c) in s[floor..end].char_indices().rev() {
        if let Some(n) = after
            && safe_boundary(c, n)
        {
            restart = floor + i + c.len_utf8();
            break;
        }
        after = Some(c);
    }
    let mut start = restart;
    loop {
        let next = next_boundary(s, start);
        if next >= end {
            return start;
        }
        start = next;
    }
}

/// Swift's `Character`s of a string: an iterator over its extended grapheme
/// clusters as `&str` slices (double-ended).
#[derive(Clone)]
pub struct Graphemes<'a> {
    s: &'a str,
    front: usize,
    back: usize,
}

impl<'a> Graphemes<'a> {
    pub fn new(s: &'a str) -> Self {
        Graphemes { s, front: 0, back: s.len() }
    }
    /// The unvisited part of the string.
    pub fn as_str(&self) -> &'a str {
        &self.s[self.front..self.back]
    }
}

impl<'a> Iterator for Graphemes<'a> {
    type Item = &'a str;
    #[inline]
    fn next(&mut self) -> Option<&'a str> {
        if self.front >= self.back {
            return None;
        }
        let end = next_boundary(self.s, self.front).min(self.back);
        let g = &self.s[self.front..end];
        self.front = end;
        Some(g)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.back - self.front;
        (n.min(1), Some(n))
    }
}

impl<'a> DoubleEndedIterator for Graphemes<'a> {
    fn next_back(&mut self) -> Option<&'a str> {
        if self.front >= self.back {
            return None;
        }
        let start = prev_boundary(self.s, self.front, self.back);
        let g = &self.s[start..self.back];
        self.back = start;
        Some(g)
    }
}

impl std::iter::FusedIterator for Graphemes<'_> {}

/// The number of extended grapheme clusters in `s` (Swift `String.count`).
pub fn grapheme_count(s: &str) -> usize {
    if s.is_ascii() {
        // Every ASCII scalar is a cluster except that CR LF is one.
        let b = s.as_bytes();
        return b.len() - b.windows(2).filter(|w| w == b"\r\n").count();
    }
    Graphemes::new(s).count()
}

/// Is `s` exactly one extended grapheme cluster?
pub fn is_single_grapheme(s: &str) -> bool {
    !s.is_empty() && next_boundary(s, 0) == s.len()
}

// ───────────────────────────────────────────── normalization

const S_BASE: u32 = 0xAC00;
const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11A7;
const L_COUNT: u32 = 19;
const V_COUNT: u32 = 21;
const T_COUNT: u32 = 28;
const N_COUNT: u32 = V_COUNT * T_COUNT;
const S_COUNT: u32 = L_COUNT * N_COUNT;

/// Canonical_Combining_Class.
#[inline]
pub fn combining_class(c: char) -> u8 {
    if (c as u32) < 0x300 {
        return 0;
    }
    tables::mph_lookup(
        c as u32,
        tables::CANONICAL_COMBINING_CLASS_SALT,
        tables::CANONICAL_COMBINING_CLASS_KV,
        |kv| kv >> 8,
        |kv| (kv & 0xff) as u8,
        0,
    )
}

/// The full canonical decomposition of a non-Hangul scalar, if it has one.
fn canonical_decomposition(c: char) -> Option<&'static [char]> {
    tables::mph_lookup(
        c as u32,
        tables::CANONICAL_DECOMPOSED_SALT,
        tables::CANONICAL_DECOMPOSED_KV,
        |kv| kv.0,
        |kv| Some(kv.1),
        None,
    )
    .map(|(start, len)| &tables::CANONICAL_DECOMPOSED_CHARS[start as usize..][..len as usize])
}

/// The primary composite of `a` followed by `b`, if any (Hangul included).
fn compose_pair(a: char, b: char) -> Option<char> {
    let (a32, b32) = (a as u32, b as u32);
    // Hangul L + V → LV
    if (L_BASE..L_BASE + L_COUNT).contains(&a32) && (V_BASE..V_BASE + V_COUNT).contains(&b32) {
        let s = S_BASE + ((a32 - L_BASE) * V_COUNT + (b32 - V_BASE)) * T_COUNT;
        return char::from_u32(s);
    }
    // Hangul LV + T → LVT
    if (S_BASE..S_BASE + S_COUNT).contains(&a32)
        && (a32 - S_BASE).is_multiple_of(T_COUNT)
        && (T_BASE + 1..T_BASE + T_COUNT).contains(&b32)
    {
        return char::from_u32(a32 + (b32 - T_BASE));
    }
    if a32 < 0x10000 && b32 < 0x10000 {
        tables::mph_lookup(
            (a32 << 16) | b32,
            tables::COMPOSITION_TABLE_SALT,
            tables::COMPOSITION_TABLE_KV,
            |kv| kv.0,
            |kv| Some(kv.1),
            None,
        )
    } else {
        tables::composition_table_astral(a, b)
    }
}

/// Appends the canonical decomposition of `c` (NFD, before reordering).
fn decompose_into(c: char, out: &mut Vec<char>) {
    let u = c as u32;
    if (S_BASE..S_BASE + S_COUNT).contains(&u) {
        let si = u - S_BASE;
        out.push(char::from_u32(L_BASE + si / N_COUNT).unwrap());
        out.push(char::from_u32(V_BASE + (si % N_COUNT) / T_COUNT).unwrap());
        let t = si % T_COUNT;
        if t != 0 {
            out.push(char::from_u32(T_BASE + t).unwrap());
        }
        return;
    }
    match canonical_decomposition(c) {
        Some(d) => out.extend_from_slice(d),
        None => out.push(c),
    }
}

/// The canonical ordering algorithm: a stable sort of each run of non-starters by combining class.
fn canonical_order(buf: &mut [char]) {
    let mut i = 0;
    while i < buf.len() {
        if combining_class(buf[i]) == 0 {
            i += 1;
            continue;
        }
        let start = i;
        while i < buf.len() && combining_class(buf[i]) != 0 {
            i += 1;
        }
        buf[start..i].sort_by_key(|&c| combining_class(c));
    }
}

/// The canonical composition algorithm, in place.
fn compose(buf: &mut Vec<char>) {
    let mut out = 0;
    let mut starter: Option<usize> = None;
    // Combining class of the last scalar kept after the starter (None if adjacent).
    let mut last_class: Option<u8> = None;
    for i in 0..buf.len() {
        let c = buf[i];
        let cc = combining_class(c);
        if let Some(si) = starter {
            let blocked = matches!(last_class, Some(lc) if lc == 0 || lc >= cc);
            if !blocked && let Some(x) = compose_pair(buf[si], c) {
                buf[si] = x;
                continue;
            }
        }
        if cc == 0 {
            starter = Some(out);
            last_class = None;
        } else if starter.is_some() {
            last_class = Some(cc);
        }
        buf[out] = c;
        out += 1;
    }
    buf.truncate(out);
}

/// NFD of `s` as scalars.
pub fn nfd_chars(s: &str) -> Vec<char> {
    let mut buf = Vec::with_capacity(s.len());
    for c in s.chars() {
        decompose_into(c, &mut buf);
    }
    canonical_order(&mut buf);
    buf
}

/// Is `s` certainly in NFC already (the NFC quick check answers Yes)?
pub fn is_nfc_quick(s: &str) -> bool {
    if s.bytes().all(|b| b < 0xCC) {
        return true;
    }
    let mut last = 0u8;
    for c in s.chars() {
        if (c as u32) < 0x300 {
            last = 0;
            continue;
        }
        let cc = combining_class(c);
        if cc != 0 && last > cc {
            return false;
        }
        if tables::qc_nfc(c) != IsNormalized::Yes {
            return false;
        }
        last = cc;
    }
    true
}

/// `s` in Normalization Form C (borrowed when it already is).
pub fn nfc(s: &str) -> Cow<'_, str> {
    if is_nfc_quick(s) {
        return Cow::Borrowed(s);
    }
    let mut buf = nfd_chars(s);
    compose(&mut buf);
    Cow::Owned(buf.into_iter().collect())
}

/// `s` in Normalization Form D.
pub fn nfd(s: &str) -> Cow<'_, str> {
    if s.bytes().all(|b| b < 0xC3) {
        // Below U+00C0 nothing decomposes.
        return Cow::Borrowed(s);
    }
    Cow::Owned(nfd_chars(s).into_iter().collect())
}

/// Canonical equivalence (Swift `String ==`). Inlined: equal bytes, or two strings of scalars
/// below U+0300 (always NFC, see [`is_trivial`]), decide it without the tables.
#[inline]
pub fn canonical_eq(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let below = |s: &str| s.bytes().all(|b| b < 0xCC);
    if below(a) && below(b) {
        return false;
    }
    canonical_eq_slow(a, b)
}

#[inline(never)]
fn canonical_eq_slow(a: &str, b: &str) -> bool {
    if is_nfc_quick(a) && is_nfc_quick(b) {
        return false;
    }
    nfc(a) == nfc(b)
}

/// Swift's `String` order: lexicographic by the Unicode scalar values of the
/// NFC forms (UTF-8 byte order is scalar order).
pub fn canonical_cmp(a: &str, b: &str) -> Ordering {
    if a == b {
        return Ordering::Equal;
    }
    nfc(a).as_bytes().cmp(nfc(b).as_bytes())
}

/// Hashes the NFC form, so canonically equivalent strings hash alike.
pub fn canonical_hash<H: std::hash::Hasher>(s: &str, h: &mut H) {
    h.write(nfc(s).as_bytes());
    h.write_u8(0xff);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_numbers() {
        let cases = [('7', Some(7)), ('٣', Some(3)), ('५', Some(5)), ('④', Some(4)), ('万', Some(10000)), ('½', None), ('x', None), ('٩', Some(9))];
        for (c, v) in cases {
            assert_eq!(whole_number_value(c), v, "{c}");
        }
        for c in (0..0x110000u32).filter_map(char::from_u32) {
            if c.to_digit(10).is_some() {
                assert_eq!(whole_number_value(c), c.to_digit(10).map(i64::from));
            }
        }
    }

    #[test]
    fn trivial_range_needs_no_tables() {
        for u in 0..0x300u32 {
            let c = char::from_u32(u).unwrap();
            assert_eq!(combining_class(c), 0, "{u:X}");
            assert_eq!(tables::qc_nfc(c), IsNormalized::Yes, "{u:X}");
            let k = cat(c);
            assert!(
                matches!(k, GC_Any | GC_Control | GC_CR | GC_LF | GC_Extended_Pictographic),
                "U+{u:04X} is {k:?}"
            );
            assert!(!is_incb_linker(c));
            assert!(tables::CANONICAL_COMBINING_CLASS_KV.iter().all(|kv| kv >> 8 != u || kv & 0xff == 0));
        }
        // Nothing below U+00C0 has a decomposition (the `nfd` fast path).
        for u in 0..0xC0u32 {
            assert!(canonical_decomposition(char::from_u32(u).unwrap()).is_none());
        }
        // Nothing composes with a second scalar below U+0300.
        for &(k, _) in tables::COMPOSITION_TABLE_KV {
            assert!(k & 0xffff >= 0x300, "{k:X}");
        }
    }

    #[test]
    fn safe_boundaries_are_boundaries() {
        // Exhaustively over a sample of scalars from every category: if a pair
        // is declared safe, no left context can join it.
        let sample: Vec<char> = "a\r\n\u{0}\u{300}\u{200D}\u{200C}\u{903}\u{600}\u{1F1E6}\u{1100}\u{1161}\u{11A8}\u{AC00}\u{AC01}\u{915}\u{94D}\u{1CF5}\u{A9}\u{1F600}\u{4E00}"
            .chars()
            .collect();
        for &x in &sample {
            for &y in &sample {
                for &a in &sample {
                    for &b in &sample {
                        if !safe_boundary(a, b) {
                            continue;
                        }
                        let s: String = [x, y, a, b].iter().collect();
                        let at = s.len() - b.len_utf8();
                        let mut pos = 0;
                        let mut found = false;
                        while pos < s.len() {
                            if pos == at {
                                found = true;
                            }
                            pos = next_boundary(&s, pos);
                        }
                        assert!(found || at == s.len(), "{s:?}: {a:?}|{b:?} declared safe");
                    }
                }
            }
        }
    }

    #[test]
    fn hangul() {
        assert_eq!(nfd("\u{AC01}"), "\u{1100}\u{1161}\u{11A8}");
        assert_eq!(nfc("\u{1100}\u{1161}\u{11A8}"), "\u{AC01}");
        assert_eq!(nfc("\u{1100}\u{1161}"), "\u{AC00}");
        assert_eq!(nfc("\u{AC00}\u{11A8}"), "\u{AC01}");
    }

    #[test]
    fn reordering_and_blocking() {
        // a + dot below (220) + dot above (230): already canonical order
        assert_eq!(nfd("a\u{307}\u{323}"), "a\u{323}\u{307}");
        assert_eq!(nfc("a\u{307}\u{323}"), "\u{1EA1}\u{307}");
        // A + ring above composes; a second ring is blocked
        assert_eq!(nfc("A\u{30A}\u{30A}"), "\u{C5}\u{30A}");
        // ANGSTROM SIGN is a singleton decomposition
        assert_eq!(nfc("\u{212B}"), "\u{C5}");
        // composition exclusions stay decomposed
        assert_eq!(nfc("\u{0958}"), "\u{0915}\u{093C}");
    }
}

// ───────────────────────────────────────────── numeric values

/// The Unicode Numeric_Value of `c` when it is a whole number (Swift's
/// `Character.wholeNumberValue`): `'7'`, `'٣'` (Arabic-Indic three), `'④'`, `'万'`; `None` for
/// `'½'` and non-numeric scalars.
#[inline]
pub fn whole_number_value(c: char) -> Option<i64> {
    if c.is_ascii() {
        return c.to_digit(10).map(i64::from);
    }
    whole_number_value_table(c)
}

#[inline(never)]
fn whole_number_value_table(c: char) -> Option<i64> {
    let cp = c as u32;
    let runs = numeric::WHOLE_NUMBERS;
    let i = runs.partition_point(|&(start, _, _)| start <= cp).checked_sub(1)?;
    let (start, len, value) = runs[i];
    (cp - start < u32::from(len)).then(|| (value + u64::from(cp - start)) as i64)
}
