//! The standard library as completion and signature help see it: the members of the core Swift
//! types that rustyswift supports, as Swift declarations.
//!
//! The members come from two places:
//! - the table below, for the members the runtime implements in Rust (`rustyswift-rt`) or the
//!   lowering maps; a unit test checks each one against the probes of
//!   `docs/book/reference/stdlib-coverage.md`, which compile and run;
//! - the core library written in Swift (`stdlib/*.swift`, compiled with every program), parsed
//!   like a user's module: its public extension members and functions.
//!
//! A type's members are those of its own section and of the protocols it conforms to
//! ([`areas`]). `Element`, `Key`, `Value`, `Bound` and `Wrapped` stand for the type's arguments.

use std::sync::OnceLock;

use super::symbols::{self, Symbol};

/// Sections: `[Area]`, then one declaration per line.
const TABLE: &str = r#"
[Sequence]
func map<T>(_ transform: (Element) throws -> T) rethrows -> [T]
func filter(_ isIncluded: (Element) throws -> Bool) rethrows -> [Element]
func reduce<Result>(_ initialResult: Result, _ nextPartialResult: (Result, Element) throws -> Result) rethrows -> Result
func reduce<Result>(into initialResult: Result, _ updateAccumulatingResult: (inout Result, Element) throws -> Void) rethrows -> Result
func forEach(_ body: (Element) throws -> Void) rethrows
func compactMap<T>(_ transform: (Element) throws -> T?) rethrows -> [T]
func flatMap<S: Sequence>(_ transform: (Element) throws -> S) rethrows -> [S.Element]
func sorted() -> [Element]
func sorted(by areInIncreasingOrder: (Element, Element) throws -> Bool) rethrows -> [Element]
func contains(_ element: Element) -> Bool
func contains(where predicate: (Element) throws -> Bool) rethrows -> Bool
func first(where predicate: (Element) throws -> Bool) rethrows -> Element?
func allSatisfy(_ predicate: (Element) throws -> Bool) rethrows -> Bool
func count(where predicate: (Element) throws -> Bool) rethrows -> Int
func min() -> Element?
func max() -> Element?
func min(by areInIncreasingOrder: (Element, Element) throws -> Bool) rethrows -> Element?
func max(by areInIncreasingOrder: (Element, Element) throws -> Bool) rethrows -> Element?
func enumerated() -> EnumeratedSequence<Self>
func reversed() -> [Element]
func joined(separator: String) -> String
func joined() -> [Element]
func prefix(_ maxLength: Int) -> [Element]
func prefix(while predicate: (Element) throws -> Bool) rethrows -> [Element]
func suffix(_ maxLength: Int) -> [Element]
func dropFirst(_ k: Int = 1) -> [Element]
func dropLast(_ k: Int = 1) -> [Element]
func drop(while predicate: (Element) throws -> Bool) rethrows -> [Element]
func trimmingPrefix(while predicate: (Element) throws -> Bool) rethrows -> [Element]
func split(separator: Element, maxSplits: Int = Int.max, omittingEmptySubsequences: Bool = true) -> [[Element]]
func split(maxSplits: Int = Int.max, omittingEmptySubsequences: Bool = true, whereSeparator isSeparator: (Element) throws -> Bool) rethrows -> [[Element]]
func elementsEqual<S: Sequence>(_ other: S) -> Bool
func starts<S: Sequence>(with possiblePrefix: S) -> Bool
func lexicographicallyPrecedes<S: Sequence>(_ other: S) -> Bool
func shuffled() -> [Element]
func makeIterator() -> Iterator
var lazy: LazySequence<Self>

[Collection]
var count: Int
var isEmpty: Bool
var first: Element?
var indices: Range<Index>
var startIndex: Index
var endIndex: Index
func firstIndex(of element: Element) -> Index?
func firstIndex(where predicate: (Element) throws -> Bool) rethrows -> Index?
func index(after i: Index) -> Index
func index(_ i: Index, offsetBy distance: Int) -> Index
func index(_ i: Index, offsetBy distance: Int, limitedBy limit: Index) -> Index?
func formIndex(after i: inout Index)
func distance(from start: Index, to end: Index) -> Int
func prefix(upTo end: Index) -> SubSequence
func prefix(through position: Index) -> SubSequence
func suffix(from start: Index) -> SubSequence
func randomElement() -> Element?

[BidirectionalCollection]
var last: Element?
func last(where predicate: (Element) throws -> Bool) rethrows -> Element?
func lastIndex(of element: Element) -> Index?
func lastIndex(where predicate: (Element) throws -> Bool) rethrows -> Index?
func index(before i: Index) -> Index

[RangeReplaceableCollection]
mutating func append(_ newElement: Element)
mutating func append<S: Sequence>(contentsOf newElements: S)
mutating func insert(_ newElement: Element, at i: Index)
mutating func insert<C: Collection>(contentsOf newElements: C, at i: Index)
mutating func remove(at i: Index) -> Element
mutating func removeFirst() -> Element
mutating func removeFirst(_ k: Int)
mutating func removeLast() -> Element
mutating func removeLast(_ k: Int)
mutating func removeAll(keepingCapacity keepCapacity: Bool = false)
mutating func removeAll(where shouldBeRemoved: (Element) throws -> Bool) rethrows
mutating func removeSubrange(_ bounds: Range<Index>)
mutating func replaceSubrange<C: Collection>(_ subrange: Range<Index>, with newElements: C)
mutating func reserveCapacity(_ n: Int)

[MutableCollection]
mutating func sort()
mutating func sort(by areInIncreasingOrder: (Element, Element) throws -> Bool) rethrows
mutating func reverse()
mutating func shuffle()
mutating func swapAt(_ i: Index, _ j: Index)
mutating func partition(by belongsInSecondPartition: (Element) throws -> Bool) rethrows -> Index

[Array]
init()
init(repeating repeatedValue: Element, count: Int)
init<S: Sequence>(_ s: S)
mutating func popLast() -> Element?
var description: String

[Dictionary]
init()
init<S: Sequence>(uniqueKeysWithValues keysAndValues: S)
init<S: Sequence>(_ keysAndValues: S, uniquingKeysWith combine: (Value, Value) throws -> Value) rethrows
init<S: Sequence>(grouping values: S, by keyForValue: (S.Element) throws -> Key) rethrows
var count: Int
var isEmpty: Bool
var keys: [Key]
var values: [Value]
mutating func updateValue(_ value: Value, forKey key: Key) -> Value?
mutating func removeValue(forKey key: Key) -> Value?
mutating func removeAll()
func mapValues<T>(_ transform: (Value) throws -> T) rethrows -> [Key: T]
func compactMapValues<T>(_ transform: (Value) throws -> T?) rethrows -> [Key: T]
func filter(_ isIncluded: ((key: Key, value: Value)) throws -> Bool) rethrows -> [Key: Value]
mutating func merge(_ other: [Key: Value], uniquingKeysWith combine: (Value, Value) throws -> Value) rethrows
func merging(_ other: [Key: Value], uniquingKeysWith combine: (Value, Value) throws -> Value) rethrows -> [Key: Value]
func first(where predicate: ((key: Key, value: Value)) throws -> Bool) rethrows -> (key: Key, value: Value)?
func contains(where predicate: ((key: Key, value: Value)) throws -> Bool) rethrows -> Bool
func sorted(by areInIncreasingOrder: ((key: Key, value: Value), (key: Key, value: Value)) throws -> Bool) rethrows -> [(key: Key, value: Value)]
func min(by areInIncreasingOrder: ((key: Key, value: Value), (key: Key, value: Value)) throws -> Bool) rethrows -> (key: Key, value: Value)?
func max(by areInIncreasingOrder: ((key: Key, value: Value), (key: Key, value: Value)) throws -> Bool) rethrows -> (key: Key, value: Value)?
func map<T>(_ transform: ((key: Key, value: Value)) throws -> T) rethrows -> [T]
func reduce<Result>(into initialResult: Result, _ updateAccumulatingResult: (inout Result, (key: Key, value: Value)) throws -> Void) rethrows -> Result
func forEach(_ body: ((key: Key, value: Value)) throws -> Void) rethrows

[Set]
init()
init<S: Sequence>(_ sequence: S)
var isEmpty: Bool
mutating func insert(_ newMember: Element) -> (inserted: Bool, memberAfterInsert: Element)
mutating func remove(_ member: Element) -> Element?
mutating func removeAll()
func contains(_ member: Element) -> Bool
func union<S: Sequence>(_ other: S) -> Set<Element>
func intersection<S: Sequence>(_ other: S) -> Set<Element>
func subtracting<S: Sequence>(_ other: S) -> Set<Element>
func symmetricDifference<S: Sequence>(_ other: S) -> Set<Element>
mutating func formUnion<S: Sequence>(_ other: S)
mutating func formIntersection<S: Sequence>(_ other: S)
mutating func subtract<S: Sequence>(_ other: S)
func isSubset<S: Sequence>(of possibleSuperset: S) -> Bool
func isSuperset<S: Sequence>(of possibleSubset: S) -> Bool
func isDisjoint<S: Sequence>(with other: S) -> Bool
func filter(_ isIncluded: (Element) throws -> Bool) rethrows -> Set<Element>

[String]
init()
init(repeating repeatedValue: String, count: Int)
init(describing instance: Any)
init<T: BinaryInteger>(_ value: T, radix: Int)
var count: Int
var isEmpty: Bool
var description: String
var utf8: String.UTF8View
var unicodeScalars: String.UnicodeScalarView
func uppercased() -> String
func lowercased() -> String
func hasPrefix(_ prefix: String) -> Bool
func hasSuffix(_ suffix: String) -> Bool
func contains(_ other: String) -> Bool
func split(separator: Character, maxSplits: Int = Int.max, omittingEmptySubsequences: Bool = true) -> [Substring]
func replacing(_ other: String, with replacement: String) -> String
func trimmingPrefix(_ prefix: String) -> Substring
mutating func trimPrefix(_ prefix: String)
mutating func trimPrefix(while predicate: (Character) throws -> Bool) rethrows
func firstRange(of other: String) -> Range<String.Index>?
func reversed() -> [Character]
func joined(separator: String) -> String
mutating func append(_ other: String)
mutating func append(contentsOf newElements: String)
mutating func insert(_ newElement: Character, at i: String.Index)
mutating func remove(at i: String.Index) -> Character

[Substring]
var count: Int
var isEmpty: Bool
func uppercased() -> String
func lowercased() -> String
func hasPrefix(_ prefix: String) -> Bool
func hasSuffix(_ suffix: String) -> Bool

[Character]
var isLetter: Bool
var isNumber: Bool
var isWhitespace: Bool
var isNewline: Bool
var isUppercase: Bool
var isLowercase: Bool
var isPunctuation: Bool
var isHexDigit: Bool
var isASCII: Bool
var asciiValue: UInt8?
var wholeNumberValue: Int?
var hexDigitValue: Int?
func uppercased() -> String
func lowercased() -> String

[Int]
static var max: Self
static var min: Self
static var zero: Self
static var bitWidth: Int
static func random(in range: Range<Self>) -> Self
var description: String
func signum() -> Self
func addingReportingOverflow(_ rhs: Self) -> (partialValue: Self, overflow: Bool)
init(exactly source: Double)
init(truncatingIfNeeded source: Int)
init(clamping source: Int)

[Double]
static var pi: Double
static var infinity: Double
static var nan: Double
static var greatestFiniteMagnitude: Double
static var leastNonzeroMagnitude: Double
static var leastNormalMagnitude: Double
static var ulpOfOne: Double
static func random(in range: Range<Double>) -> Double
var description: String

[Bool]
mutating func toggle()
static func random() -> Bool
var description: String

[Optional]
func map<U>(_ transform: (Wrapped) throws -> U) rethrows -> U?
func flatMap<U>(_ transform: (Wrapped) throws -> U?) rethrows -> U?

[Result]
func get() throws -> Success
func map<NewSuccess>(_ transform: (Success) -> NewSuccess) -> Result<NewSuccess, Failure>
func mapError<NewFailure>(_ transform: (Failure) -> NewFailure) -> Result<Success, NewFailure>
func flatMap<NewSuccess>(_ transform: (Success) -> Result<NewSuccess, Failure>) -> Result<NewSuccess, Failure>

[Range]
var lowerBound: Bound
var upperBound: Bound
var count: Int
var isEmpty: Bool
func contains(_ element: Bound) -> Bool
func clamped(to limits: Self) -> Self
func overlaps(_ other: Self) -> Bool

[Global]
func print(_ items: Any..., separator: String = " ", terminator: String = "\n")
func debugPrint(_ items: Any..., separator: String = " ", terminator: String = "\n")
func swap<T>(_ a: inout T, _ b: inout T)
func type<T>(of value: T) -> Any.Type
func abs<T: Comparable>(_ x: T) -> T
func zip<S1: Sequence, S2: Sequence>(_ sequence1: S1, _ sequence2: S2) -> Zip2Sequence<S1, S2>
func stride<T: Strideable>(from start: T, to end: T, by stride: T.Stride) -> StrideTo<T>
func stride<T: Strideable>(from start: T, through end: T, by stride: T.Stride) -> StrideThrough<T>
func sequence<T>(first: T?, next: (T) -> T?) -> UnfoldFirstSequence<T>
func repeatElement<T>(_ element: T, count n: Int) -> Repeated<T>
"#;

/// The standard library's types and protocols, for completion of names.
pub const TYPE_NAMES: &[&str] = &[
    "Int", "Int8", "Int16", "Int32", "Int64", "UInt", "UInt8", "UInt16", "UInt32", "UInt64", "Double", "Float", "Bool",
    "String", "Substring", "Character", "Array", "ArraySlice", "ContiguousArray", "Dictionary", "Set", "Optional",
    "Result", "Range", "ClosedRange", "Never", "Void", "Any", "AnyObject", "AnySequence", "AnyIterator", "Error",
    "Equatable", "Hashable", "Comparable", "CustomStringConvertible", "Identifiable", "CaseIterable", "Codable",
    "Sequence", "IteratorProtocol", "Collection", "BidirectionalCollection", "RandomAccessCollection",
    "MutableCollection", "RangeReplaceableCollection", "Sendable", "Hasher", "Numeric", "BinaryInteger",
    "FixedWidthInteger", "SignedInteger", "UnsignedInteger", "FloatingPoint", "BinaryFloatingPoint", "Strideable",
];

/// What a conformance to one of the standard library's protocols requires, as a stub to insert.
pub const REQUIREMENTS: &[(&str, &str)] = &[
    ("Equatable", "static func == (lhs: Self, rhs: Self) -> Bool"),
    ("Comparable", "static func < (lhs: Self, rhs: Self) -> Bool"),
    ("Hashable", "func hash(into hasher: inout Hasher)"),
    ("CustomStringConvertible", "var description: String"),
    ("Identifiable", "var id: ID"),
    ("IteratorProtocol", "mutating func next() -> Element?"),
    ("Sequence", "func makeIterator() -> Iterator"),
    ("Error", ""),
];

/// The sections whose members a type has: its own and its protocols'. `None` for a type the
/// standard library does not define.
pub fn areas(head: &str) -> Option<&'static [&'static str]> {
    const COLL: &[&str] = &["Sequence", "Collection", "BidirectionalCollection"];
    Some(match head {
        "Array" | "ArraySlice" | "ContiguousArray" => {
            &["Array", "Sequence", "Collection", "BidirectionalCollection", "RangeReplaceableCollection", "MutableCollection"]
        }
        "Dictionary" => &["Dictionary", "Sequence", "Collection"],
        "Set" => &["Set", "Sequence", "Collection"],
        "String" => &["String", "Sequence", "Collection", "BidirectionalCollection", "RangeReplaceableCollection"],
        "Substring" => &["Substring", "String", "Sequence", "Collection", "BidirectionalCollection"],
        "Character" => &["Character"],
        "Range" | "ClosedRange" => &["Range", "Sequence", "Collection", "BidirectionalCollection"],
        "Int" | "Int8" | "Int16" | "Int32" | "Int64" | "UInt" | "UInt8" | "UInt16" | "UInt32" | "UInt64" => &["Int"],
        "Double" | "Float" => &["Double"],
        "Bool" => &["Bool"],
        "Optional" => &["Optional"],
        "Result" => &["Result"],
        "Sequence" => &["Sequence"],
        "Collection" => &COLL[..2],
        "BidirectionalCollection" => COLL,
        _ => return None,
    })
}

/// The protocols of the core library (`stdlib/*.swift`) whose extensions reach a type.
fn core_protocols(head: &str) -> &'static [&'static str] {
    match head {
        "Int" | "Int8" | "Int16" | "Int32" | "Int64" => &["BinaryInteger", "FixedWidthInteger", "SignedInteger", "Strideable"],
        "UInt" | "UInt8" | "UInt16" | "UInt32" | "UInt64" => &["BinaryInteger", "FixedWidthInteger", "UnsignedInteger", "Strideable"],
        "Double" | "Float" => &["FloatingPoint", "BinaryFloatingPoint", "Strideable"],
        "Array" | "ArraySlice" | "ContiguousArray" | "Set" | "Dictionary" | "String" | "Substring" | "Range" | "ClosedRange" => {
            &["Sequence", "Collection"]
        }
        _ => &[],
    }
}

/// A standard library member.
#[derive(Clone, Debug)]
pub struct StdMember {
    pub area: &'static str,
    pub name: String,
    pub decl: String,
}

fn table() -> &'static Vec<StdMember> {
    static T: OnceLock<Vec<StdMember>> = OnceLock::new();
    T.get_or_init(|| {
        let mut out = vec![];
        let mut area = "";
        for line in TABLE.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if let Some(a) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                area = TABLE_AREAS.iter().find(|x| **x == a).copied().unwrap_or("");
                continue;
            }
            if let Some(name) = decl_name(line) {
                out.push(StdMember { area, name, decl: line.to_string() });
            }
        }
        out
    })
}

const TABLE_AREAS: &[&str] = &[
    "Sequence", "Collection", "BidirectionalCollection", "RangeReplaceableCollection", "MutableCollection", "Array",
    "Dictionary", "Set", "String", "Substring", "Character", "Int", "Double", "Bool", "Optional", "Result", "Range",
    "Global",
];

/// The name a declaration line declares (`func map<T>(…)` → `map`, `var count: Int` → `count`,
/// `init(…)` → `init`).
pub fn decl_name(decl: &str) -> Option<String> {
    let mut words = decl.split_whitespace().peekable();
    while let Some(w) = words.next() {
        let rest = match w {
            "func" | "var" | "let" | "case" => words.next()?,
            _ if w.starts_with("init") => return Some("init".into()),
            _ => continue,
        };
        let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if name.is_empty() {
            // an operator (`static func == (…)`)
            return Some(rest.chars().take_while(|c| !c.is_alphanumeric() && *c != '(' && *c != '<').collect());
        }
        return Some(name);
    }
    None
}

/// The core library's public declarations: (the extended type or protocol, `None` for a global,
/// its member).
fn core() -> &'static Vec<(Option<String>, Symbol)> {
    static C: OnceLock<Vec<(Option<String>, Symbol)>> = OnceLock::new();
    C.get_or_init(|| {
        const FILES: &[&str] = &[
            include_str!("../../../../stdlib/Algorithm.swift"),
            include_str!("../../../../stdlib/Assert.swift"),
            include_str!("../../../../stdlib/FloatingPoint.swift"),
            include_str!("../../../../stdlib/Identifiable.swift"),
            include_str!("../../../../stdlib/InputStream.swift"),
            include_str!("../../../../stdlib/LosslessStringConvertible.swift"),
            include_str!("../../../../stdlib/Integers.swift"),
            include_str!("../../../../stdlib/Math.swift"),
            include_str!("../../../../stdlib/Numeric.swift"),
            include_str!("../../../../stdlib/Partition.swift"),
            include_str!("../../../../stdlib/Rethrows.swift"),
            include_str!("../../../../stdlib/Sequence.swift"),
            include_str!("../../../../stdlib/Set.swift"),
            include_str!("../../../../stdlib/Stride.swift"),
            include_str!("../../../../stdlib/Swap.swift"),
            include_str!("../../../../stdlib/Zip.swift"),
        ];
        let public = |s: &Symbol| s.decl.split_whitespace().take_while(|w| *w != "func" && *w != "var" && *w != "let").any(|w| w == "public") && !s.name.starts_with('_') && !s.name.starts_with("ts_");
        let mut out = vec![];
        for src in FILES {
            for s in symbols::outline(src) {
                if let Some(t) = s.name.strip_prefix("extension ") {
                    let t = t.to_string();
                    out.extend(s.children.into_iter().filter(public).map(|c| (Some(t.clone()), c)));
                } else if s.kind == 12 && public(&s) {
                    out.push((None, s));
                }
            }
        }
        out
    })
}

/// A declaration without its attributes and `public`: `@inlinable public func f()` → `func f()`.
fn clean(decl: &str) -> String {
    let words = decl.split(' ').peekable();
    let mut out = vec![];
    for w in words {
        if out.is_empty() && (w.starts_with('@') || w == "public") {
            continue;
        }
        out.push(w);
    }
    out.join(" ")
}

/// A member, for completion: (name, declaration as written).
pub type Member = (String, String);

/// The members of the standard library type `head` (`Array`, `Int`, …), without duplicates.
pub fn members(head: &str) -> Vec<Member> {
    let mut out: Vec<Member> = vec![];
    let mut push = |name: String, decl: String| {
        let decl = clean(&decl);
        if !out.iter().any(|(n, d)| *n == name && *d == decl) {
            out.push((name, decl));
        }
    };
    if let Some(areas) = areas(head) {
        for a in areas {
            for m in table().iter().filter(|m| m.area == *a) {
                push(m.name.clone(), m.decl.clone());
            }
        }
    }
    let protos = core_protocols(head);
    for (t, s) in core() {
        if t.as_deref().is_some_and(|t| t == head || protos.contains(&t)) {
            push(s.name.clone(), s.decl.clone());
        }
    }
    out
}

/// The standard library's global functions.
pub fn globals() -> Vec<Member> {
    let mut out: Vec<Member> = table().iter().filter(|m| m.area == "Global").map(|m| (m.name.clone(), m.decl.clone())).collect();
    for (t, s) in core() {
        if t.is_none() {
            let decl = clean(&s.decl);
            if !out.iter().any(|(n, d)| *n == s.name && *d == decl) {
                out.push((s.name.clone(), decl));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every member of the table is one the probes of the coverage page compile and run, in an
    /// area of the page that the member's section stands for.
    #[test]
    fn the_table_lists_only_covered_members() {
        let page = include_str!("../../../../docs/book/reference/stdlib-coverage.md");
        // the page's sections, by heading
        let mut sections: Vec<(String, String)> = vec![];
        for line in page.lines() {
            if let Some(h) = line.strip_prefix("## ") {
                sections.push((h.to_string(), String::new()));
            } else if let Some(s) = sections.last_mut() {
                s.1.push_str(line);
                s.1.push('\n');
            }
        }
        let page_areas = |area: &'static str| -> Vec<&'static str> {
            match area {
                "Global" => vec!["Global functions", "Sequence", "stride", "Int"],
                "Int" => vec!["Int", "Fixed-width integers"],
                "Double" => vec!["Double", "Float"],
                "Array" => vec!["Array", "RangeReplaceableCollection"],
                "Sequence" | "Collection" | "BidirectionalCollection" | "RangeReplaceableCollection" | "MutableCollection" => {
                    vec!["Array", "Sequence", "Collection", "BidirectionalCollection", "RangeReplaceableCollection", "MutableCollection", "String"]
                }
                "Dictionary" => vec!["Dictionary"],
                "Set" => vec!["Set"],
                "String" => vec!["String", "Substring"],
                "Substring" => vec!["Substring", "String"],
                "Optional" => vec!["Optional"],
                a => vec![a],
            }
        };
        let is_word = |text: &str, w: &str| {
            text.match_indices(w).any(|(i, _)| {
                let before = text[..i].chars().next_back();
                let after = text[i + w.len()..].chars().next();
                !before.is_some_and(|c| c.is_alphanumeric() || c == '_') && !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
            })
        };
        let mut missing = vec![];
        for m in table() {
            assert!(!m.area.is_empty(), "a member outside a known section: {}", m.decl);
            let found = page_areas(m.area).iter().any(|a| {
                sections.iter().any(|(h, body)| h == a && (is_word(body, &m.name) || m.name == "init" && body.contains("init")))
            });
            if !found {
                missing.push(format!("[{}] {}", m.area, m.decl));
            }
        }
        assert!(missing.is_empty(), "not in docs/book/reference/stdlib-coverage.md:\n{}", missing.join("\n"));
    }

    #[test]
    fn members_merge_the_table_and_the_core_library() {
        let names = |h: &str| members(h).into_iter().map(|m| m.0).collect::<Vec<_>>();
        let a = names("Array");
        for n in ["append", "map", "count", "first", "last", "sort", "popLast"] {
            assert!(a.iter().any(|i: &String| i == n), "Array.{n}");
        }
        let i = names("Int");
        for n in ["isMultiple", "quotientAndRemainder", "max", "description"] {
            assert!(i.iter().any(|i: &String| i == n), "Int.{n}");
        }
        assert!(names("Double").iter().any(|i: &String| i == "squareRoot"));
        assert!(!names("Array").iter().any(|n| n.starts_with("ts_") || n.starts_with('_')));
        let g: Vec<String> = globals().into_iter().map(|m| m.0).collect();
        for n in ["print", "min", "max", "zip", "stride", "sqrt"] {
            assert!(g.iter().any(|i| i == n), "global {n}");
        }
        assert_eq!(decl_name("static func == (lhs: Self, rhs: Self) -> Bool").as_deref(), Some("=="));
        assert_eq!(decl_name("mutating func append(_ x: Element)").as_deref(), Some("append"));
        assert_eq!(decl_name("init(repeating x: Element, count: Int)").as_deref(), Some("init"));
    }
}
