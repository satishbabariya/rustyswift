//! Swift `String` (Rust `str`/`String`) with Swift's Unicode semantics:
//!
//! * the elements are `Character`s, i.e. **extended grapheme clusters**
//!   (`"🇨🇭".count == 1`, `"e\u{301}".count == 1`), so `count`, iteration,
//!   `first`/`last`, `reversed()`, `prefix`/`suffix`, `dropFirst`/`dropLast`,
//!   `removeLast()` and friends all work on clusters;
//! * searching (`contains`, `hasPrefix`, `split`, `replacing`…)
//!   matches whole clusters under canonical equivalence, as Swift does;
//! * integer indices and offsets (`firstIndex(of:)`) count `Character`s.
//!
//! `==`, `<` and hashing on `String` itself are Rust's (bytes): see
//! [`crate::compare`] for the canonical comparisons the compiler emits.
//! Text made only of scalars below U+0300 without `'\r'` (all ASCII, Latin-1)
//! takes byte-level fast paths that give identical answers.

use crate::character::Character;
use crate::unicode::{self, Graphemes};
use crate::util;

/// A string-like argument: `String`, `&str`, `&String`, `char` or `Character`.
/// Used for Swift parameters that take `StringProtocol` or `Character`.
pub trait StrPiece {
    /// Calls `f` with the argument as `&str`.
    fn with_str<R>(&self, f: impl FnOnce(&str) -> R) -> R;
}
impl StrPiece for str {
    fn with_str<R>(&self, f: impl FnOnce(&str) -> R) -> R {
        f(self)
    }
}
impl StrPiece for String {
    fn with_str<R>(&self, f: impl FnOnce(&str) -> R) -> R {
        f(self)
    }
}
impl StrPiece for char {
    fn with_str<R>(&self, f: impl FnOnce(&str) -> R) -> R {
        f(self.encode_utf8(&mut [0; 4]))
    }
}
impl StrPiece for Character {
    fn with_str<R>(&self, f: impl FnOnce(&str) -> R) -> R {
        f(self.as_str())
    }
}
impl<T: StrPiece + ?Sized> StrPiece for &T {
    fn with_str<R>(&self, f: impl FnOnce(&str) -> R) -> R {
        (**self).with_str(f)
    }
}
impl<T: StrPiece + ?Sized> StrPiece for &mut T {
    fn with_str<R>(&self, f: impl FnOnce(&str) -> R) -> R {
        (**self).with_str(f)
    }
}

/// The `Character`s of a string slice (double-ended).
#[derive(Clone)]
pub struct Characters<'a>(Graphemes<'a>);

impl<'a> Characters<'a> {
    /// The characters of `s`.
    pub fn new(s: &'a str) -> Self {
        Characters(Graphemes::new(s))
    }
    /// The not yet visited part of the string.
    pub fn as_str(&self) -> &'a str {
        self.0.as_str()
    }
}
impl Iterator for Characters<'_> {
    type Item = Character;
    #[inline]
    fn next(&mut self) -> Option<Character> {
        self.0.next().map(Character::from_cluster)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}
impl DoubleEndedIterator for Characters<'_> {
    fn next_back(&mut self) -> Option<Character> {
        self.0.next_back().map(Character::from_cluster)
    }
}
impl std::iter::FusedIterator for Characters<'_> {}

/// The `Character`s of an owned `String` (what `for c in s` iterates).
#[derive(Clone)]
pub struct IntoCharacters {
    s: String,
    front: usize,
    back: usize,
}
impl IntoCharacters {
    /// Takes ownership of `s`.
    pub fn new(s: String) -> Self {
        let back = s.len();
        IntoCharacters { s, front: 0, back }
    }
}
impl Iterator for IntoCharacters {
    type Item = Character;
    fn next(&mut self) -> Option<Character> {
        if self.front >= self.back {
            return None;
        }
        let end = unicode::next_boundary(&self.s, self.front).min(self.back);
        let c = Character::from_cluster(&self.s[self.front..end]);
        self.front = end;
        Some(c)
    }
}
impl DoubleEndedIterator for IntoCharacters {
    fn next_back(&mut self) -> Option<Character> {
        if self.front >= self.back {
            return None;
        }
        let start = unicode::prev_boundary(&self.s, self.front, self.back);
        let c = Character::from_cluster(&self.s[start..self.back]);
        self.back = start;
        Some(c)
    }
}

/// Byte offset of the end of the first `n` clusters (or `s.len()`).
fn skip_clusters(s: &str, n: usize) -> usize {
    if unicode::is_trivial(s) {
        return s.char_indices().nth(n).map_or(s.len(), |(i, _)| i);
    }
    let mut g = Graphemes::new(s);
    for _ in 0..n {
        if g.next().is_none() {
            break;
        }
    }
    s.len() - g.as_str().len()
}

/// Byte offset of the start of the last `n` clusters (or 0).
fn skip_clusters_back(s: &str, n: usize) -> usize {
    if unicode::is_trivial(s) {
        return if n == 0 { s.len() } else { s.char_indices().rev().nth(n - 1).map_or(0, |(i, _)| i) };
    }
    let mut g = Graphemes::new(s);
    for _ in 0..n {
        if g.next_back().is_none() {
            break;
        }
    }
    g.as_str().len()
}

/// If the clusters of `needle` match the clusters of `hay` starting at byte
/// `at` (a cluster boundary), the byte offset where the match ends.
fn match_at(hay: &str, at: usize, needle: &[&str]) -> Option<usize> {
    let mut g = Graphemes::new(&hay[at..]);
    for n in needle {
        let h = g.next()?;
        if !unicode::canonical_eq(h, n) {
            return None;
        }
    }
    Some(hay.len() - g.as_str().len())
}

/// The non-overlapping matches of `needle` in `hay` as byte ranges: whole
/// clusters compared under canonical equivalence (Swift's `Character` matching).
/// An empty needle matches nothing.
fn find_all(hay: &str, needle: &str, first_only: bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for_each_match(hay, needle, |a, b| {
        out.push((a, b));
        !first_only
    });
    out
}

/// Calls `f` with each match of [`find_all`], in order, while it returns true.
fn for_each_match(hay: &str, needle: &str, mut f: impl FnMut(usize, usize) -> bool) {
    if needle.is_empty() {
        return;
    }
    if unicode::is_trivial(hay) && unicode::is_trivial(needle) {
        for (i, m) in hay.match_indices(needle) {
            if !f(i, i + m.len()) {
                return;
            }
        }
        return;
    }
    let needle: Vec<&str> = Graphemes::new(needle).collect();
    let mut pos = 0;
    while pos < hay.len() {
        if let Some(end) = match_at(hay, pos, &needle) {
            if !f(pos, end) {
                return;
            }
            pos = end;
        } else {
            pos = unicode::next_boundary(hay, pos);
        }
    }
}

/// The pieces of `hay` between the matches of `sep`, the empty ones left out if `omit_empty`.
fn split_pieces_where(hay: &str, sep: &str, omit_empty: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut last = 0;
    let mut piece = |a: usize, b: usize| {
        if !(omit_empty && a == b) {
            out.push(hay[a..b].to_string());
        }
    };
    for_each_match(hay, sep, |a, b| {
        piece(last, a);
        last = b;
        true
    });
    piece(last, hay.len());
    out
}

/// `hay` with the first `max` matches of `of` replaced by `with`.
fn replace_matches<P: StrPiece, Q: StrPiece>(hay: &str, of: P, with: Q, max: usize) -> String {
    of.with_str(|of| {
        with.with_str(|with| {
            let mut out = String::with_capacity(hay.len());
            let mut last = 0;
            for (a, b) in find_all(hay, of, false).into_iter().take(max) {
                out.push_str(&hay[last..a]);
                out.push_str(with);
                last = b;
            }
            out.push_str(&hay[last..]);
            out
        })
    })
}

/// A byte range of `s` (on cluster boundaries) as a range of character offsets.
fn char_range(s: &str, (a, b): (usize, usize)) -> std::ops::Range<i64> {
    let lo = util::int(unicode::grapheme_count(&s[..a]));
    lo..lo + util::int(unicode::grapheme_count(&s[a..b]))
}

/// Splits `s` at the clusters `is_sep` accepts (Swift `split` on a String).
#[track_caller]
fn split_clusters(s: &str, mut is_sep: impl FnMut(Character) -> bool, max_splits: i64, omit_empty: bool) -> Vec<String> {
    let pieces = crate::sequence::split_impl(
        Graphemes::new(s),
        |g: &&str| is_sep(Character::from_cluster(g)),
        max_splits,
        omit_empty,
    );
    pieces.into_iter().map(|p| p.concat()).collect()
}

/// Swift `String` read-only API, implemented for `str`, so also for `String`
/// (through autoderef). The shared sequence algorithms over its [`Character`] elements
/// (`ts_map`, `forEach`, `enumerated`, `sorted`, …) come from
/// [`SwiftSequence`](crate::sequence::SwiftSequence).
pub trait SwiftString: crate::sequence::SwiftElements<crate::sequence::kind::Text, Element = Character> {

    /// Swift `count` (renamed): the number of `Character`s (grapheme clusters).
    fn ts_count(&self) -> i64;
    /// Swift `isEmpty`.
    fn isEmpty(&self) -> bool;
    /// Swift `contains(_:)` (renamed: collides with `str::contains`): a
    /// substring or a `Character`, matched on whole clusters.
    fn ts_contains<P: StrPiece>(&self, p: P) -> bool;
    /// Swift `hasPrefix(_:)` (whole clusters, canonical equivalence).
    fn hasPrefix<P: StrPiece>(&self, p: P) -> bool;
    /// Swift `hasSuffix(_:)` (whole clusters, canonical equivalence).
    fn hasSuffix<P: StrPiece>(&self, p: P) -> bool;
    /// Swift `starts(with:)`, the same as `hasPrefix` for strings.
    fn starts__with<P: StrPiece>(&self, p: P) -> bool;
    /// Swift `trimmingPrefix(_:)`: the text without a leading `p`, else all of it.
    fn trimmingPrefix<P: StrPiece>(&self, p: P) -> String;
    /// Swift `lowercased()`.
    fn lowercased(&self) -> String;
    /// Swift `uppercased()`.
    fn uppercased(&self) -> String;
    /// Swift `split(separator:)`: drops empty pieces, as Swift does by default.
    fn split__separator<P: StrPiece>(&self, sep: P) -> Vec<String>;
    /// Swift `split(whereSeparator:)`: pieces between the characters the
    /// predicate accepts, empty pieces dropped.
    fn split__whereSeparator<F: FnMut(Character) -> bool>(&self, f: F) -> Vec<String>;
    /// Swift `split(separator:omittingEmptySubsequences:)` (a `Character` separator).
    fn split__separator_omittingEmptySubsequences<P: StrPiece>(&self, sep: P, omit: bool) -> Vec<String>;
    /// Swift `split(separator:maxSplits:)` (a `Character` separator).
    fn split__separator_maxSplits<P: StrPiece>(&self, sep: P, maxSplits: i64) -> Vec<String>;
    /// Swift `split(separator:maxSplits:omittingEmptySubsequences:)` (a `Character` separator).
    fn split__separator_maxSplits_omittingEmptySubsequences<P: StrPiece>(&self, sep: P, maxSplits: i64, omit: bool) -> Vec<String>;
    /// Swift `prefix(while:)`.
    fn prefix__while<F: FnMut(Character) -> bool>(&self, f: F) -> String;
    /// Swift `drop(while:)`.
    fn drop__while<F: FnMut(Character) -> bool>(&self, f: F) -> String;
    /// Swift `trimmingPrefix(while:)`: the same as `drop(while:)`.
    fn trimmingPrefix__while<F: FnMut(Character) -> bool>(&self, f: F) -> String;
    /// Swift `replacing(_:with:)`: every match replaced (whole clusters, canonical
    /// equivalence).
    fn replacing___with<P: StrPiece, Q: StrPiece>(&self, of: P, with: Q) -> String;
    /// Swift `replacing(_:with:maxReplacements:)`: at most the first `n` matches replaced.
    fn replacing___with_maxReplacements<P: StrPiece, Q: StrPiece>(&self, of: P, with: Q, n: i64) -> String;
    /// Swift `firstRange(of:)`: the character offsets (`String.Index`es) of the first match.
    /// An empty needle matches at `startIndex`, as in Swift.
    fn firstRange__of<P: StrPiece>(&self, p: P) -> Option<std::ops::Range<i64>>;
    /// Swift `ranges(of:)`: the character offsets of every non-overlapping match.
    fn ranges__of<P: StrPiece>(&self, p: P) -> Vec<std::ops::Range<i64>>;
    /// Swift `filter(_:)` on a String, returning a String.
    fn ts_filter<F: FnMut(Character) -> bool>(&self, f: F) -> String;
    /// Swift `reversed()` (the characters in reverse order). Returns a String,
    /// so `String(s.reversed())` is just a copy.
    fn reversed(&self) -> String;
    /// Swift `prefix(_:)`: at most the first `n` characters.
    fn prefix(&self, n: i64) -> String;
    /// Swift `suffix(_:)`: at most the last `n` characters.
    fn suffix(&self, n: i64) -> String;
    /// Swift `dropFirst()`.
    fn dropFirst(&self) -> String;
    /// Swift `dropLast()`.
    fn dropLast(&self) -> String;
    /// Swift `dropFirst(_:)` (arity overload, renamed by the compiler).
    fn ts_dropFirst_1(&self, n: i64) -> String;
    /// Swift `dropLast(_:)` (arity overload, renamed by the compiler).
    fn ts_dropLast_1(&self, n: i64) -> String;
    /// Swift `last` (renamed).
    fn ts_last(&self) -> Option<Character>;
    /// Swift `firstIndex(of:)` as a character offset.
    fn firstIndex__of<P: StrPiece>(&self, c: P) -> Option<i64>;
    /// Swift `lastIndex(of:)` as a character offset.
    fn lastIndex__of<P: StrPiece>(&self, c: P) -> Option<i64>;
    /// Swift `unicodeScalars` (as an Array of scalars).
    fn unicodeScalars(&self) -> Vec<char>;
    /// Swift `utf8` (as an Array of bytes).
    fn utf8(&self) -> Vec<u8>;
    /// Swift `utf16` (as an Array of code units).
    fn utf16(&self) -> Vec<u16>;
    /// `s.utf8.count`, without building the bytes
    fn ts_utf8_count(&self) -> i64;
    /// `s.utf16.count`, without building the code units
    fn ts_utf16_count(&self) -> i64;
    /// `s.unicodeScalars.count`, without building the scalars
    fn ts_unicodeScalars_count(&self) -> i64;
    /// Foundation `precomposedStringWithCanonicalMapping` (NFC).
    fn precomposedStringWithCanonicalMapping(&self) -> String;
    /// Foundation `decomposedStringWithCanonicalMapping` (NFD).
    fn decomposedStringWithCanonicalMapping(&self) -> String;
}

/// The characters (extended grapheme clusters), in order.
impl crate::sequence::SwiftElements<crate::sequence::kind::Text> for str {
    type Element = Character;
    fn ts_elems(&self) -> impl Iterator<Item = Character> + '_ {
        Characters::new(self)
    }
    fn ts_first_element(&self) -> Option<Character> {
        Graphemes::new(self).next().map(Character::from_cluster)
    }
    /// A `String` is a `Collection`: its `underestimatedCount` is its `count`.
    fn ts_underestimated_count(&self) -> i64 {
        self.ts_count()
    }
}

impl SwiftString for str {
    fn ts_count(&self) -> i64 {
        util::int(unicode::grapheme_count(self))
    }
    fn isEmpty(&self) -> bool {
        self.is_empty()
    }
    fn ts_contains<P: StrPiece>(&self, p: P) -> bool {
        p.with_str(|p| p.is_empty() || !find_all(self, p, true).is_empty())
    }
    fn hasPrefix<P: StrPiece>(&self, p: P) -> bool {
        p.with_str(|p| {
            if unicode::is_trivial(self) && unicode::is_trivial(p) {
                return self.starts_with(p);
            }
            let needle: Vec<&str> = Graphemes::new(p).collect();
            match_at(self, 0, &needle).is_some()
        })
    }
    fn hasSuffix<P: StrPiece>(&self, p: P) -> bool {
        p.with_str(|p| {
            if unicode::is_trivial(self) && unicode::is_trivial(p) {
                return self.ends_with(p);
            }
            let mut hay = Graphemes::new(self);
            Graphemes::new(p).rev().all(|n| hay.next_back().is_some_and(|h| unicode::canonical_eq(h, n)))
        })
    }
    fn starts__with<P: StrPiece>(&self, p: P) -> bool {
        self.hasPrefix(p)
    }
    fn trimmingPrefix<P: StrPiece>(&self, p: P) -> String {
        p.with_str(|p| {
            let needle: Vec<&str> = Graphemes::new(p).collect();
            match match_at(self, 0, &needle) {
                Some(end) => self[end..].to_string(),
                None => self.to_string(),
            }
        })
    }
    fn lowercased(&self) -> String {
        self.to_lowercase()
    }
    fn uppercased(&self) -> String {
        self.to_uppercase()
    }
    fn split__separator<P: StrPiece>(&self, sep: P) -> Vec<String> {
        sep.with_str(|sep| split_pieces_where(self, sep, true))
    }
    fn split__whereSeparator<F: FnMut(Character) -> bool>(&self, mut f: F) -> Vec<String> {
        split_clusters(self, &mut f, i64::MAX, true)
    }
    fn split__separator_omittingEmptySubsequences<P: StrPiece>(&self, sep: P, omit: bool) -> Vec<String> {
        sep.with_str(|sep| {
            let sep = Character::from(sep);
            split_clusters(self, |c| c == sep, i64::MAX, omit)
        })
    }
    #[track_caller]
    fn split__separator_maxSplits<P: StrPiece>(&self, sep: P, maxSplits: i64) -> Vec<String> {
        sep.with_str(|sep| {
            let sep = Character::from(sep);
            split_clusters(self, |c| c == sep, maxSplits, true)
        })
    }
    #[track_caller]
    fn split__separator_maxSplits_omittingEmptySubsequences<P: StrPiece>(&self, sep: P, maxSplits: i64, omit: bool) -> Vec<String> {
        sep.with_str(|sep| {
            let sep = Character::from(sep);
            split_clusters(self, |c| c == sep, maxSplits, omit)
        })
    }
    fn prefix__while<F: FnMut(Character) -> bool>(&self, mut f: F) -> String {
        let mut end = 0;
        for g in Graphemes::new(self) {
            if !f(Character::from_cluster(g)) {
                break;
            }
            end += g.len();
        }
        self[..end].to_string()
    }
    fn drop__while<F: FnMut(Character) -> bool>(&self, f: F) -> String {
        let n = self.prefix__while(f).len();
        self[n..].to_string()
    }
    fn trimmingPrefix__while<F: FnMut(Character) -> bool>(&self, f: F) -> String {
        self.drop__while(f)
    }
    fn replacing___with<P: StrPiece, Q: StrPiece>(&self, of: P, with: Q) -> String {
        replace_matches(self, of, with, usize::MAX)
    }
    #[track_caller]
    fn replacing___with_maxReplacements<P: StrPiece, Q: StrPiece>(&self, of: P, with: Q, n: i64) -> String {
        replace_matches(self, of, with, util::count(n, "replace"))
    }
    fn firstRange__of<P: StrPiece>(&self, p: P) -> Option<std::ops::Range<i64>> {
        p.with_str(|p| {
            if p.is_empty() {
                return Some(0..0);
            }
            find_all(self, p, true).first().map(|&m| char_range(self, m))
        })
    }
    fn ranges__of<P: StrPiece>(&self, p: P) -> Vec<std::ops::Range<i64>> {
        p.with_str(|p| find_all(self, p, false).into_iter().map(|m| char_range(self, m)).collect())
    }
    fn ts_filter<F: FnMut(Character) -> bool>(&self, mut f: F) -> String {
        let mut out = String::with_capacity(self.len());
        for g in Graphemes::new(self) {
            if f(Character::from_cluster(g)) {
                out.push_str(g);
            }
        }
        out
    }
    fn reversed(&self) -> String {
        // Forward segmentation is linear for every input; repeated
        // `next_back` can rescan long runs of regional indicators.
        let clusters: Vec<&str> = Graphemes::new(self).collect();
        let mut out = String::with_capacity(self.len());
        for g in clusters.into_iter().rev() {
            out.push_str(g);
        }
        out
    }
    #[track_caller]
    fn prefix(&self, n: i64) -> String {
        self[..skip_clusters(self, util::count(n, "take"))].to_string()
    }
    #[track_caller]
    fn suffix(&self, n: i64) -> String {
        self[skip_clusters_back(self, util::count(n, "take"))..].to_string()
    }
    fn dropFirst(&self) -> String {
        self.ts_dropFirst_1(1)
    }
    fn dropLast(&self) -> String {
        self.ts_dropLast_1(1)
    }
    #[track_caller]
    fn ts_dropFirst_1(&self, n: i64) -> String {
        self[skip_clusters(self, util::count(n, "drop"))..].to_string()
    }
    #[track_caller]
    fn ts_dropLast_1(&self, n: i64) -> String {
        self[..skip_clusters_back(self, util::count(n, "drop"))].to_string()
    }
    fn ts_last(&self) -> Option<Character> {
        Graphemes::new(self).next_back().map(Character::from_cluster)
    }
    fn firstIndex__of<P: StrPiece>(&self, c: P) -> Option<i64> {
        c.with_str(|c| Graphemes::new(self).position(|g| unicode::canonical_eq(g, c)).map(util::int))
    }
    fn lastIndex__of<P: StrPiece>(&self, c: P) -> Option<i64> {
        c.with_str(|c| {
            let mut last = None;
            for (i, g) in Graphemes::new(self).enumerate() {
                if unicode::canonical_eq(g, c) {
                    last = Some(util::int(i));
                }
            }
            last
        })
    }
    fn unicodeScalars(&self) -> Vec<char> {
        self.chars().collect()
    }
    fn utf8(&self) -> Vec<u8> {
        self.as_bytes().to_vec()
    }
    fn utf16(&self) -> Vec<u16> {
        self.encode_utf16().collect()
    }
    fn ts_utf8_count(&self) -> i64 {
        self.len() as i64
    }
    fn ts_utf16_count(&self) -> i64 {
        self.chars().map(char::len_utf16).sum::<usize>() as i64
    }
    fn ts_unicodeScalars_count(&self) -> i64 {
        self.chars().count() as i64
    }
    fn precomposedStringWithCanonicalMapping(&self) -> String {
        unicode::nfc(self).into_owned()
    }
    fn decomposedStringWithCanonicalMapping(&self) -> String {
        unicode::nfd(self).into_owned()
    }
}

/// Swift `String` mutating methods on `String`.
pub trait SwiftStringMut {
    /// Swift `append(_:)` (renamed), taking a `String`, `&str` or `Character`.
    fn ts_append<P: StrPiece>(&mut self, p: P);
    /// Swift `append(contentsOf:)`.
    fn append__contentsOf<P: StrPiece>(&mut self, p: P);
    /// Swift `removeLast()`: the last `Character` (traps when empty).
    fn removeLast(&mut self) -> Character;
    /// Swift `removeFirst()`: the first `Character` (traps when empty).
    fn removeFirst(&mut self) -> Character;
    /// Swift `popLast()`.
    fn popLast(&mut self) -> Option<Character>;
    /// Swift `removeAll()`.
    fn removeAll(&mut self);
    /// Swift `removeAll(keepingCapacity:)`.
    fn removeAll__keepingCapacity(&mut self, keep: bool);
    /// Swift `removeAll(where:)`: drops the Characters the predicate accepts.
    fn removeAll__where<F: FnMut(Character) -> bool>(&mut self, f: F);
    /// Swift `trimPrefix(_:)` (mutating `trimmingPrefix(_:)`).
    fn trimPrefix<P: StrPiece>(&mut self, p: P);
    /// Swift `trimPrefix(while:)`.
    fn trimPrefix__while<F: FnMut(Character) -> bool>(&mut self, f: F);
    /// Swift `removeFirst(_:)` (arity overload, renamed by the compiler).
    fn ts_removeFirst_1(&mut self, k: i64);
    /// Swift `removeLast(_:)` (arity overload, renamed by the compiler).
    fn ts_removeLast_1(&mut self, k: i64);
    /// Swift `insert(_:at:)`: inserts a `Character` at a `String.Index`.
    fn insert___at<P: StrPiece>(&mut self, c: P, i: i64);
    /// Swift `insert(contentsOf:at:)`.
    fn insert__contentsOf_at<P: StrPiece>(&mut self, c: P, i: i64);
    /// Swift `remove(at:)`: removes and returns the `Character` at a `String.Index`.
    fn remove__at(&mut self, i: i64) -> Character;
    /// Swift `replaceSubrange(_:with:)`: replaces the characters in a range of
    /// `String.Index`es (any range kind) with a string or `Character`.
    fn replaceSubrange___with<R: crate::subscript::SliceRange, P: StrPiece>(&mut self, r: R, with: P);
    /// Swift `removeSubrange(_:)`: removes the characters in a range of `String.Index`es.
    fn removeSubrange<R: crate::subscript::SliceRange>(&mut self, r: R);
    /// Swift `replace(_:with:)`: replaces every match in place.
    fn replace___with<P: StrPiece, Q: StrPiece>(&mut self, of: P, with: Q);
}

impl SwiftStringMut for String {
    fn ts_append<P: StrPiece>(&mut self, p: P) {
        p.with_str(|p| self.push_str(p))
    }
    fn append__contentsOf<P: StrPiece>(&mut self, p: P) {
        p.with_str(|p| self.push_str(p))
    }
    #[track_caller]
    fn removeLast(&mut self) -> Character {
        self.popLast()
            .unwrap_or_else(|| panic!("Fatal error: Can't remove last element from an empty collection"))
    }
    #[track_caller]
    fn removeFirst(&mut self) -> Character {
        if self.is_empty() {
            panic!("Fatal error: Can't remove first element from an empty collection");
        }
        let end = unicode::next_boundary(self, 0);
        let c = Character::from_cluster(&self[..end]);
        self.drain(..end);
        c
    }
    fn popLast(&mut self) -> Option<Character> {
        if self.is_empty() {
            return None;
        }
        let start = unicode::prev_boundary(self, 0, self.len());
        let c = Character::from_cluster(&self[start..]);
        self.truncate(start);
        Some(c)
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
    fn removeAll__where<F: FnMut(Character) -> bool>(&mut self, mut f: F) {
        *self = self.ts_filter(|c| !f(c));
    }
    fn trimPrefix<P: StrPiece>(&mut self, p: P) {
        *self = self.trimmingPrefix(p);
    }
    fn trimPrefix__while<F: FnMut(Character) -> bool>(&mut self, f: F) {
        *self = self.drop__while(f);
    }
    #[track_caller]
    fn ts_removeFirst_1(&mut self, k: i64) {
        let k = util::count(k, "remove");
        if k > unicode::grapheme_count(self) {
            panic!("Fatal error: Can't remove more items from a collection than it contains");
        }
        let end = skip_clusters(self, k);
        self.drain(..end);
    }
    #[track_caller]
    fn ts_removeLast_1(&mut self, k: i64) {
        let k = util::count(k, "remove");
        if k > unicode::grapheme_count(self) {
            panic!("Fatal error: Can't remove more items from a collection than it contains");
        }
        let start = skip_clusters_back(self, k);
        self.truncate(start);
    }
    #[track_caller]
    fn insert___at<P: StrPiece>(&mut self, c: P, i: i64) {
        let at = string_offset(self, i, true);
        c.with_str(|c| self.insert_str(at, c))
    }
    #[track_caller]
    fn insert__contentsOf_at<P: StrPiece>(&mut self, c: P, i: i64) {
        self.insert___at(c, i)
    }
    #[track_caller]
    fn remove__at(&mut self, i: i64) -> Character {
        let start = string_offset(self, i, false);
        let end = unicode::next_boundary(self, start);
        let c = Character::from_cluster(&self[start..end]);
        self.drain(start..end);
        c
    }
    #[track_caller]
    fn replaceSubrange___with<R: crate::subscript::SliceRange, P: StrPiece>(&mut self, r: R, with: P) {
        let b = r.ts_bounds(unicode::grapheme_count(self));
        let lo = skip_clusters(self, b.start);
        let hi = lo + skip_clusters(&self[lo..], b.end - b.start);
        with.with_str(|w| self.replace_range(lo..hi, w))
    }
    #[track_caller]
    fn removeSubrange<R: crate::subscript::SliceRange>(&mut self, r: R) {
        self.replaceSubrange___with(r, "")
    }
    fn replace___with<P: StrPiece, Q: StrPiece>(&mut self, of: P, with: Q) {
        *self = replace_matches(self, of, with, usize::MAX);
    }
}

// ───────────────────────────── String.Index
//
// A Swift `String.Index` is lowered to the `Int` character offset (the same
// value `firstIndex(of:)` returns), so indices compare, print and do arithmetic
// like `Int`. Every use walks the grapheme clusters (O(n)).

/// The byte offset of character offset `i` in `s`; `end_ok` admits `endIndex`.
#[track_caller]
fn string_offset(s: &str, i: i64, end_ok: bool) -> usize {
    let n = unicode::grapheme_count(s);
    match usize::try_from(i) {
        Ok(u) if u < n || (end_ok && u == n) => skip_clusters(s, u),
        _ => panic!("Fatal error: String index is out of bounds"),
    }
}

/// Swift `String.Index` navigation, with indices as character offsets.
pub trait SwiftStringIndex {
    /// Swift `startIndex` (always 0).
    fn startIndex(&self) -> i64;
    /// Swift `endIndex` (the character count).
    fn endIndex(&self) -> i64;
    /// Swift `index(after:)`.
    fn index__after(&self, i: i64) -> i64;
    /// Swift `index(before:)`.
    fn index__before(&self, i: i64) -> i64;
    /// Swift `index(_:offsetBy:)`.
    fn index___offsetBy(&self, i: i64, n: i64) -> i64;
    /// Swift `index(_:offsetBy:limitedBy:)`: `nil` when the limit is passed.
    fn index___offsetBy_limitedBy(&self, i: i64, n: i64, limit: i64) -> Option<i64>;
    /// Swift `distance(from:to:)`.
    fn distance__from_to(&self, a: i64, b: i64) -> i64;
}
impl SwiftStringIndex for str {
    fn startIndex(&self) -> i64 {
        0
    }
    fn endIndex(&self) -> i64 {
        self.ts_count()
    }
    #[track_caller]
    fn index__after(&self, i: i64) -> i64 {
        if i < 0 || i >= self.ts_count() {
            panic!("Fatal error: String index is out of bounds");
        }
        i + 1
    }
    #[track_caller]
    fn index__before(&self, i: i64) -> i64 {
        if i <= 0 || i > self.ts_count() {
            panic!("Fatal error: String index is out of bounds");
        }
        i - 1
    }
    #[track_caller]
    fn index___offsetBy(&self, i: i64, n: i64) -> i64 {
        let j = i + n;
        if i < 0 || j < 0 || j > self.ts_count() {
            panic!("Fatal error: String index is out of bounds");
        }
        j
    }
    #[track_caller]
    fn index___offsetBy_limitedBy(&self, i: i64, n: i64, limit: i64) -> Option<i64> {
        let j = i + n;
        if (n >= 0 && limit >= i && j > limit) || (n < 0 && limit <= i && j < limit) {
            return None;
        }
        Some(self.index___offsetBy(i, n))
    }
    fn distance__from_to(&self, a: i64, b: i64) -> i64 {
        b - a
    }
}

macro_rules! string_range_get {
    ($($R:ty),*) => {$(
        /// `s[r]` with a range of `String.Index`es: the substring (a `String`).
        impl crate::subscript::SubscriptGet<$R> for str {
            type Value = String;
            #[track_caller]
            fn ts_get(&self, r: $R) -> String {
                use crate::subscript::SliceRange;
                let b = r.ts_bounds(unicode::grapheme_count(self));
                let lo = skip_clusters(self, b.start);
                let hi = lo + skip_clusters(&self[lo..], b.end - b.start);
                self[lo..hi].to_string()
            }
        }
    )*};
}
string_range_get!(
    std::ops::Range<i64>,
    std::ops::RangeInclusive<i64>,
    std::ops::RangeFrom<i64>,
    std::ops::RangeTo<i64>,
    std::ops::RangeToInclusive<i64>,
    std::ops::RangeFull
);
/// `s[bytes: r]`: the bytes of `s` in the range `r` of byte offsets (`usize`), as Rust's string
/// search returns them (`s.find("x")`), copied to a `String` (#445, #440). A bound inside a
/// character, or past the end, traps. (A range of integers in `s[r]` counts characters.)
#[track_caller]
pub fn ts_byte_slice<R: std::slice::SliceIndex<str, Output = str>>(s: &str, r: R) -> String {
    match s.get(r) {
        Some(t) => t.to_string(),
        None => panic!("Fatal error: String byte offset is out of bounds or not on a character boundary"),
    }
}
/// `s[i]` with a `String.Index`: the `Character` there.
impl crate::subscript::SubscriptGet<i64> for str {
    type Value = Character;
    #[track_caller]
    fn ts_get(&self, i: i64) -> Character {
        let start = string_offset(self, i, false);
        Character::from_cluster(&self[start..unicode::next_boundary(self, start)])
    }
}
impl<I> crate::subscript::SubscriptGet<I> for String
where
    str: crate::subscript::SubscriptGet<I>,
{
    type Value = <str as crate::subscript::SubscriptGet<I>>::Value;
    #[track_caller]
    fn ts_get(&self, i: I) -> Self::Value {
        self.as_str().ts_get(i)
    }
}

/// Swift `joined()` / `joined(separator:)` on arrays of strings (`[String]`, `[&str]`, `[Character]`).
pub trait SwiftJoined {
    /// Swift `joined()`.
    fn joined(&self) -> String;
    /// Swift `joined(separator:)`.
    fn joined__separator<P: StrPiece>(&self, sep: P) -> String;
}

impl<S: StrPiece> SwiftJoined for [S] {
    fn joined(&self) -> String {
        let mut out = String::new();
        for s in self {
            s.with_str(|s| out.push_str(s));
        }
        out
    }
    fn joined__separator<P: StrPiece>(&self, sep: P) -> String {
        sep.with_str(|sep| {
            let mut out = String::new();
            for (i, s) in self.iter().enumerate() {
                if i > 0 {
                    out.push_str(sep);
                }
                s.with_str(|s| out.push_str(s));
            }
            out
        })
    }
}

/// `joined()` / `joined(separator:)` on the program's own sequences of strings (#359).
impl<S: crate::sequence::UserSequence + ?Sized> SwiftJoined for S
where
    S::Element: StrPiece,
{
    fn joined(&self) -> String {
        self.ts_elems().collect::<Vec<_>>().joined()
    }
    fn joined__separator<P: StrPiece>(&self, sep: P) -> String {
        self.ts_elems().collect::<Vec<_>>().joined__separator(sep)
    }
}

// ───────────────────────────────────────────── `for c in s`

/// Wrapper for the `for`-loop lowering, so that a String iterates its
/// `Character`s while every other sequence keeps Rust's `IntoIterator`:
///
/// ```text
/// for x in e { … }   →   for x in ::rustyswift_rt::ForIn::new(e).ts_iter() { … }
/// ```
///
/// Method resolution (autoref specialization) picks [`ForInText`] (by-value
/// receiver) for `String`, `&String`, `&str` and `&mut String`, and
/// [`ForInSeq`] (by-reference receiver, probed later) for any `IntoIterator`.
pub struct ForIn<T>(std::cell::Cell<Option<T>>);

impl<T> ForIn<T> {
    /// Wraps the sequence expression of a `for` loop.
    pub fn new(v: T) -> Self {
        ForIn(std::cell::Cell::new(Some(v)))
    }
}

/// `for c in string`: the `Character`s. Priority 1.
pub trait ForInText {
    /// The iterator.
    type Iter: Iterator<Item = Character>;
    /// The `Character`s of the wrapped string.
    fn ts_iter(self) -> Self::Iter;
}
impl ForInText for ForIn<String> {
    type Iter = IntoCharacters;
    fn ts_iter(self) -> IntoCharacters {
        IntoCharacters::new(self.0.into_inner().unwrap_or_default())
    }
}
impl<'a> ForInText for ForIn<&'a String> {
    type Iter = Characters<'a>;
    fn ts_iter(self) -> Characters<'a> {
        Characters::new(self.0.into_inner().map_or("", |s| s.as_str()))
    }
}
impl<'a> ForInText for ForIn<&'a mut String> {
    type Iter = Characters<'a>;
    fn ts_iter(self) -> Characters<'a> {
        Characters::new(self.0.into_inner().map_or("", |s| s.as_str()))
    }
}
impl<'a> ForInText for ForIn<&'a str> {
    type Iter = Characters<'a>;
    fn ts_iter(self) -> Characters<'a> {
        Characters::new(self.0.into_inner().unwrap_or(""))
    }
}

/// `for x in object` over a class object that is a sequence (#359): Rust's `IntoIterator`
/// cannot be implemented for `Rc<C>`, so the loop asks the storage for its iterator
/// ([`SwiftClassSequence`](crate::sequence::SwiftClassSequence)). Priority 1.
pub trait ForInObject {
    /// The iterator.
    type Iter: Iterator;
    /// The iterator of the wrapped object.
    fn ts_iter(self) -> Self::Iter;
}
impl<C: crate::sequence::SwiftClassSequence + ?Sized> ForInObject for ForIn<std::rc::Rc<C>> {
    type Iter = C::Iter;
    fn ts_iter(self) -> C::Iter {
        C::ts_class_iter(&self.0.into_inner().expect("ForIn used twice"))
    }
}
impl<C: crate::sequence::SwiftClassSequence + ?Sized> ForInObject for ForIn<&std::rc::Rc<C>> {
    type Iter = C::Iter;
    fn ts_iter(self) -> C::Iter {
        C::ts_class_iter(self.0.into_inner().expect("ForIn used twice"))
    }
}

/// `for x in seq` for every other sequence: `IntoIterator`. Priority 2.
pub trait ForInSeq<T: IntoIterator> {
    /// `seq.into_iter()`.
    fn ts_iter(&self) -> T::IntoIter;
}
impl<T: IntoIterator> ForInSeq<T> for ForIn<T> {
    fn ts_iter(&self) -> T::IntoIter {
        self.0.take().expect("ForIn used twice").into_iter()
    }
}

// ───────────────────────────── `String(decoding:as:)`

/// A Unicode encoding named as a value: `UTF8.self`, `UTF16.self`, `Unicode.Scalar…`.
pub trait SwiftUnicodeCodec {
    /// The code unit (`UInt8` for UTF-8, `UInt16` for UTF-16, `UInt32` for UTF-32).
    type CodeUnit;
    /// Decodes the units, replacing ill-formed sequences with U+FFFD as Swift does.
    fn ts_decode(units: Vec<Self::CodeUnit>) -> String;
}
/// Swift `UTF8` (`Unicode.UTF8`); `UTF8.self` lowers to this unit value.
#[derive(Clone, Copy, Debug, Default)]
pub struct UTF8;
/// Swift `UTF16` (`Unicode.UTF16`); `UTF16.self` lowers to this unit value.
#[derive(Clone, Copy, Debug, Default)]
pub struct UTF16;
/// Swift `UTF32` (`Unicode.UTF32`); `UTF32.self` lowers to this unit value.
#[derive(Clone, Copy, Debug, Default)]
pub struct UTF32;
impl SwiftUnicodeCodec for UTF8 {
    type CodeUnit = u8;
    fn ts_decode(units: Vec<u8>) -> String {
        match String::from_utf8(units) {
            Ok(s) => s,
            Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
        }
    }
}
impl SwiftUnicodeCodec for UTF16 {
    type CodeUnit = u16;
    fn ts_decode(units: Vec<u16>) -> String {
        String::from_utf16_lossy(&units)
    }
}
impl SwiftUnicodeCodec for UTF32 {
    type CodeUnit = u32;
    fn ts_decode(units: Vec<u32>) -> String {
        units.into_iter().map(|u| char::from_u32(u).unwrap_or('\u{FFFD}')).collect()
    }
}

/// Swift `String(decoding:as:)` → `String::init__decoding_as(units, UTF8)`. The units are
/// any sequence of the codec's code unit (`[UInt8]` for `UTF8.self`).
pub trait SwiftStringDecoding {
    /// Swift `String(decoding:as:)`.
    fn init__decoding_as<C: SwiftUnicodeCodec, S: IntoIterator<Item = C::CodeUnit>>(units: S, codec: C) -> String;
}
impl SwiftStringDecoding for String {
    fn init__decoding_as<C: SwiftUnicodeCodec, S: IntoIterator<Item = C::CodeUnit>>(units: S, _codec: C) -> String {
        C::ts_decode(units.into_iter().collect())
    }
}
