//! Swift `String` (Rust `str`/`String`). Swift counts grapheme clusters; tswift
//! counts `char`s (Unicode scalars). Indices are character offsets (`i64`).

use crate::sequence::seq_core;
use crate::util;

/// A string-like argument: `String`, `&str`, `&String` or `char`.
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

/// Swift `String` read-only API, implemented for `str`, so also for `String`
/// (through autoderef). Includes the shared sequence algorithms over
/// `Character` (`char`) elements: `ts_map`, `forEach`, `enumerated`, `sorted`, …
pub trait SwiftString {
    /// Swift `Element` (`Character` → `char`).
    type Element;
    /// The characters, in order.
    fn ts_elems(&self) -> impl Iterator<Item = Self::Element> + '_;
    seq_core!();

    /// Swift `count` (renamed): the number of characters.
    fn ts_count(&self) -> i64;
    /// Swift `isEmpty`.
    fn isEmpty(&self) -> bool;
    /// Swift `contains(_:)` (renamed: collides with `str::contains`): substring or character.
    fn ts_contains<P: StrPiece>(&self, p: P) -> bool;
    /// Swift `hasPrefix(_:)`.
    fn hasPrefix<P: StrPiece>(&self, p: P) -> bool;
    /// Swift `hasSuffix(_:)`.
    fn hasSuffix<P: StrPiece>(&self, p: P) -> bool;
    /// Swift `starts(with:)`, the same as `hasPrefix` for strings.
    fn starts__with<P: StrPiece>(&self, p: P) -> bool;
    /// Swift `lowercased()`.
    fn lowercased(&self) -> String;
    /// Swift `uppercased()`.
    fn uppercased(&self) -> String;
    /// Swift `split(separator:)`: drops empty pieces, as Swift does by default.
    fn split__separator<P: StrPiece>(&self, sep: P) -> Vec<String>;
    /// Foundation `components(separatedBy:)`: keeps empty pieces.
    fn components__separatedBy<P: StrPiece>(&self, sep: P) -> Vec<String>;
    /// Foundation `replacingOccurrences(of:with:)`.
    fn replacingOccurrences__of_with<P: StrPiece, Q: StrPiece>(&self, of: P, with: Q) -> String;
    /// Swift `filter(_:)` on a String, returning a String.
    fn ts_filter<F: FnMut(char) -> bool>(&self, f: F) -> String;
    /// Swift `reversed()`. Returns a String, so `String(s.reversed())` is just a copy.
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
    fn ts_last(&self) -> Option<char>;
    /// Swift `firstIndex(of:)` as a character offset.
    fn firstIndex__of(&self, c: char) -> Option<i64>;
}

impl SwiftString for str {
    type Element = char;
    fn ts_elems(&self) -> impl Iterator<Item = char> + '_ {
        self.chars()
    }
    fn ts_count(&self) -> i64 {
        self.chars().count() as i64
    }
    fn isEmpty(&self) -> bool {
        self.is_empty()
    }
    fn ts_contains<P: StrPiece>(&self, p: P) -> bool {
        p.with_str(|p| self.contains(p))
    }
    fn hasPrefix<P: StrPiece>(&self, p: P) -> bool {
        p.with_str(|p| self.starts_with(p))
    }
    fn hasSuffix<P: StrPiece>(&self, p: P) -> bool {
        p.with_str(|p| self.ends_with(p))
    }
    fn starts__with<P: StrPiece>(&self, p: P) -> bool {
        self.hasPrefix(p)
    }
    fn lowercased(&self) -> String {
        self.to_lowercase()
    }
    fn uppercased(&self) -> String {
        self.to_uppercase()
    }
    fn split__separator<P: StrPiece>(&self, sep: P) -> Vec<String> {
        sep.with_str(|sep| {
            self.split(sep)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect()
        })
    }
    fn components__separatedBy<P: StrPiece>(&self, sep: P) -> Vec<String> {
        sep.with_str(|sep| self.split(sep).map(String::from).collect())
    }
    fn replacingOccurrences__of_with<P: StrPiece, Q: StrPiece>(&self, of: P, with: Q) -> String {
        of.with_str(|of| {
            if of.is_empty() {
                self.to_string()
            } else {
                with.with_str(|with| self.replace(of, with))
            }
        })
    }
    fn ts_filter<F: FnMut(char) -> bool>(&self, mut f: F) -> String {
        self.chars().filter(|c| f(*c)).collect()
    }
    fn reversed(&self) -> String {
        self.chars().rev().collect()
    }
    #[track_caller]
    fn prefix(&self, n: i64) -> String {
        self.chars().take(util::count(n, "take")).collect()
    }
    #[track_caller]
    fn suffix(&self, n: i64) -> String {
        let n = util::count(n, "take");
        let len = self.chars().count();
        self.chars().skip(len.saturating_sub(n)).collect()
    }
    fn dropFirst(&self) -> String {
        self.ts_dropFirst_1(1)
    }
    fn dropLast(&self) -> String {
        self.ts_dropLast_1(1)
    }
    #[track_caller]
    fn ts_dropFirst_1(&self, n: i64) -> String {
        self.chars().skip(util::count(n, "drop")).collect()
    }
    #[track_caller]
    fn ts_dropLast_1(&self, n: i64) -> String {
        let n = util::count(n, "drop");
        let len = self.chars().count();
        self.chars().take(len.saturating_sub(n)).collect()
    }
    fn ts_last(&self) -> Option<char> {
        self.chars().next_back()
    }
    fn firstIndex__of(&self, c: char) -> Option<i64> {
        self.chars().position(|x| x == c).map(util::int)
    }
}

/// Swift `String` mutating methods on `String`.
pub trait SwiftStringMut {
    /// Swift `append(_:)` (renamed), taking a `String`, `&str` or `Character`.
    fn ts_append<P: StrPiece>(&mut self, p: P);
    /// Swift `append(contentsOf:)`.
    fn append__contentsOf<P: StrPiece>(&mut self, p: P);
    /// Swift `removeLast()` (traps when empty).
    fn removeLast(&mut self) -> char;
    /// Swift `removeFirst()` (traps when empty).
    fn removeFirst(&mut self) -> char;
    /// Swift `popLast()`.
    fn popLast(&mut self) -> Option<char>;
    /// Swift `removeAll()`.
    fn removeAll(&mut self);
}

impl SwiftStringMut for String {
    fn ts_append<P: StrPiece>(&mut self, p: P) {
        p.with_str(|p| self.push_str(p))
    }
    fn append__contentsOf<P: StrPiece>(&mut self, p: P) {
        p.with_str(|p| self.push_str(p))
    }
    #[track_caller]
    fn removeLast(&mut self) -> char {
        self.pop()
            .unwrap_or_else(|| panic!("Fatal error: Can't remove last element from an empty collection"))
    }
    #[track_caller]
    fn removeFirst(&mut self) -> char {
        if self.is_empty() {
            panic!("Fatal error: Can't remove first element from an empty collection");
        }
        self.remove(0)
    }
    fn popLast(&mut self) -> Option<char> {
        self.pop()
    }
    fn removeAll(&mut self) {
        self.clear()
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
