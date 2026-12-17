# Strings and characters

A `String` is Rust's `String`: an owned, growable buffer of UTF-8. The runtime gives it Swift's API
and Swift's Unicode semantics: a string is a sequence of **extended grapheme clusters** (what a
reader perceives as characters), and text is compared by **canonical equivalence**.

Strings move like any other non-`Copyable` value. Use `borrowing String` for parameters that only
read, and `copy s` for an independent copy. See [Values and ownership](ownership.md).

## Literals and interpolation

```swift
let name = "Ada"
let year = 1843
print("\(name) wrote the first program in \(year).")
print("tab\tquote\" unicode \u{1F600}")
print("""
    multi-line,
      indentation kept relative to the closing quotes
    """)
print(#"raw: \n is not a newline"#)
```

```output
Ada wrote the first program in 1843.
tab	quote" unicode 😀
multi-line,
  indentation kept relative to the closing quotes
raw: \n is not a newline
```

See [Lexical structure](lexical-structure.md#string-literals) for every form.

## Building strings

`+` concatenates without consuming its operands, and `+=` appends:

```swift
var s = "Hello"
let name = "Ada"
s += ", \(name)"
s += "!"
let t = s + " " + name
print(s)
print(t)
print(String(repeating: "ab", count: 3))
print(["a", "b", "c"].joined(separator: "+"))
print(String(42) + String(2.5))
```

```output
Hello, Ada!
Hello, Ada! Ada
ababab
a+b+c
422.5
```

## Counting and Unicode

`count` is the number of grapheme clusters. A flag, a family emoji, or an `e` followed by a
combining accent are each one character. The `utf8` and `unicodeScalars` views count code units and
scalars:

```swift
let flag = "🇨🇭"
let family = "👨‍👩‍👧"
let accent = "e\u{301}"
print(flag.count, family.count, accent.count)
print(flag.utf8.count, family.unicodeScalars.count, accent.unicodeScalars.count)
print("héllo".count, "héllo".utf8.count)
```

```output
1 1 1
8 5 2
5 6
```

Prefixes, suffixes, searching and splitting work on whole clusters, under canonical equivalence:
`"cafe\u{301}"` (an `e` plus a combining accent) has the prefix `"caf\u{E9}"` (a precomposed `é`),
but not the prefix `"cafe"`, exactly as in Swift.

```swift
let decomposed = "cafe\u{301}"
print(decomposed.hasPrefix("caf\u{E9}"), decomposed.hasPrefix("cafe"))
print(decomposed.contains("\u{E9}"), decomposed.count)
```

```output
true false
true 4
```

**Equality is canonical.** `==`, `<` and the other comparisons treat the two spellings of `café`
as equal, as Swift does, and so do `switch` patterns:

```swift
let a = "caf\u{E9}"
let b = "cafe\u{301}"
print(a == b, a < "d")
switch b {
case "caf\u{E9}": print("matched canonically")
default: print("no match")
}
```

```output
true true
matched canonically
```

Inside generic code (`T: Equatable` with `T = String`) the comparison is Rust's byte-wise one,
because the compiler does not know that the operands are text.

`Dictionary` and `Set` keys of type `String` are compared byte for byte (as in Rust), so the two
spellings are two different keys; normalize them with `precomposedStringWithCanonicalMapping` when
that matters. `Character` keys are canonical:

```swift
let accents: Set<Character> = ["\u{E9}", "e\u{301}"]
let byKey: [String: Int] = ["caf\u{E9}": 1]
print(accents.count, byKey["cafe\u{301}"] == nil)
```

```output
1 true
```

## Common methods

```swift
let s = "Hello, Ada!"
print(s.isEmpty, s.count)
print(s.lowercased(), s.uppercased())
print(s.hasPrefix("Hello"), s.hasSuffix("!"), s.contains("Ada"))
print(s.prefix(5), s.suffix(4), s.dropFirst(7), s.dropLast(1))
print("a,b,,c".split(separator: ","), "a,b,,c".split(separator: ",", omittingEmptySubsequences: false))
print(s.replacing("Ada", with: "Grace"), s.replacing("l", with: "L"))
print(String(s.reversed()))
print(Int("42")! + 1, Int("4x") == nil)
```

```output
false 11
hello, ada! HELLO, ADA!
true true true
Hello Ada! Ada! Hello, Ada
["a", "b", "c"] ["a", "b", "", "c"]
Hello, Grace! HeLLo, Ada!
!adA ,olleH
43 true
```

Every other method of Rust's `String` and `str` can be called by its Rust name
([Rust interop](rust-interop.md#calling-rust-methods)). A `Unicode.Scalar` is Rust's `char`, so
its methods and functions such as `std.primitive.char.is_numeric` work as patterns. Rust counts
bytes: `find` returns a byte offset, not a `String.Index`.

```swift
let line = "  x=1; y=22 \n"
print("[" + line.trim() + "]")
let fields = line.trim().split(borrow "; ").map { String($0) }
print(fields, line.find(borrow "y"))
print("a1b22c".split(std.primitive.char.is_numeric).map { String($0) })
```

```output
[x=1; y=22]
["x=1", "y=22"] Optional(7)
["a", "b", "", "c"]
```

The Foundation-style `trimmingCharacters(in:)`, `CharacterSet`, `capitalized`,
`padding(toLength:withPad:startingAt:)`, `range(of:)`, `replacingOccurrences(of:with:)` and
`String(format:)` are deprecated; [Foundation-style string APIs](foundation.md) lists their
replacements.

## Characters

A `Character` is one extended grapheme cluster: a letter, a letter with combining marks, a flag, an
emoji with modifiers. It is a small `Copyable` value (the runtime's `rustyswift_rt::Character`), and it
compares canonically. Character literals use double quotes where a `Character` is expected, or
single quotes (`'x'`, a RustySwift addition).

```swift
let c: Character = "7"
let d: Character = 'x'
let flag: Character = "🇨🇭"
let accent: Character = "e\u{301}"
print(c.isNumber, c.wholeNumberValue!, d.isLetter, d.asciiValue!, d.uppercased())
print(flag, accent == "\u{E9}", Character("a").isUppercase)
```

```output
true 7 true 120 X
🇨🇭 true false
```

A literal that is not exactly one grapheme cluster is not a `Character`.

The context includes an argument for an element of a `[Character]` or of one of its slices, a
key of a dictionary whose keys are characters, and the other branch of a `?:` whose first branch is
a `Character`:

```swift
let chars = Array("[x](y)")
let groups = Dictionary(grouping: ["apple", "avocado", "banana"], by: { $0.first! })
print(chars.firstIndex(of: "]")!, chars[1...].firstIndex(of: "(")!, String(chars[3...]))
print(groups["a"]!)
print(String("a,b".map { $0.isLetter ? $0 : " " }))
```

```output
2 3 (y)
["apple", "avocado"]
a b
```

## Iterating over characters

`for c in s` iterates over the characters of a string, as in Swift. `Array(s)` makes an array of
them, and `String(chars)` joins characters back into a string. Like every `for` loop, `for c in s`
consumes `s`; loop over `borrow s` to keep the string.

```swift
let word = "héllo"
for c in borrow word {
    print(c, terminator: "|")
}
print()
for (i, c) in word.enumerated() where i < 2 {
    print(i, c)
}
let letters = Array(word)
print(letters, letters.count, String(letters.reversed()))
print(word.first!, word.last!, word.filter { $0 != "l" }, word.map { $0.uppercased() })
```

```output
h|é|l|l|o|
0 h
1 é
["h", "é", "l", "l", "o"] 5 olléh
h o héo ["H", "É", "L", "L", "O"]
```

## Indices

Swift's `String.Index` API works: `startIndex`, `endIndex`, `index(after:)`, `index(before:)`,
`index(_:offsetBy:)` (and `limitedBy:`), `distance(from:to:)`, `firstIndex(of:)`,
`lastIndex(of:)`, `firstRange(of:)` and `ranges(of:)` (with `lowerBound` and `upperBound`),
`s[i]` for a `Character`, `s[a..<b]`, `s[..<i]`, `s[i...]` for a substring, `insert(_:at:)`,
`insert(contentsOf:at:)`, `remove(at:)`, `removeSubrange(_:)` and `replaceSubrange(_:with:)`.

```swift
let s = "Hello, Swift"
let comma = s.firstIndex(of: ",")!
let start: String.Index = s.index(comma, offsetBy: 2)
print(s[..<comma], s[start...], s[s.index(after: s.startIndex)])
var t = copy s
t.insert("!", at: t.endIndex)
print(t, t.distance(from: t.startIndex, to: t.endIndex))
if let r = t.firstRange(of: "Swift") {
    print(r.lowerBound, r.upperBound, t[r])
    t.replaceSubrange(r, with: "rustyswift")
}
print(t)
t.removeSubrange(t.index(t.endIndex, offsetBy: -12)...)
print(t)
```

```output
Hello Swift e
Hello, Swift! 13
7 12 Swift
Hello, rustyswift!
Hello,
```

A `String.Index` is an `Int` counting characters from the start, so it prints and compares as a
number, and an index of one string can be used with another. Each use walks the string from the
start (O(n)); use `Array(s)` when you need many random accesses. A substring is a new `String`
(there is no separate `Substring` type).

## Views

`utf8`, `utf16` and `unicodeScalars` are arrays of the code units or scalars (Swift's are lazy
views). `precomposedStringWithCanonicalMapping` and `decomposedStringWithCanonicalMapping` give
NFC and NFD. `s.unicodeScalars.append(c)` (and `append(contentsOf:)`) appends to the string itself.

```swift
print("ab".utf8, "é".unicodeScalars.count, "e\u{301}".decomposedStringWithCanonicalMapping.count)
```

```output
[97, 98] 1 1
```

A `UnicodeScalar` (`Unicode.Scalar`) is a Rust `char`. `UnicodeScalar(b)` with a `UInt8` always
succeeds; with a wider integer it returns an optional (`nil` for a surrogate or a value past
`0x10FFFF`). `value` is the code point, and `Character(scalar)` makes a character. A
double-quoted literal of one scalar is a `Unicode.Scalar` where one is expected.

`String(decoding: units, as: UTF8.self)` builds a string from code units (`UTF16.self` and
`UTF32.self` work too); ill-formed sequences become U+FFFD, as in Swift.

```swift
let c: Character = "a"
let next = Character(Unicode.Scalar(c.asciiValue! + 1))
let z: Unicode.Scalar = "z"
print(next, Unicode.Scalar(UInt32(0x1F600))!, "é".unicodeScalars[0].value, z.value)
print(String(decoding: [0x48, 0x69, 0xE2, 0x9C, 0x93] as [UInt8], as: UTF8.self))
```

```output
b 😀 233 122
Hi✓
```

## Rust's methods

The Rust methods of `String` and `str` are available too, under their Rust names: `s.len()` (UTF-8
bytes), `s.chars()` (Unicode scalars), `s.to_lowercase()`, `s.trim()`. They have Rust's semantics:
`chars()` yields scalars, not grapheme clusters.

```swift
let s = "  e\u{301}  "
print(s.len(), s.trim().count, s.chars().count())
```

```output
7 1 6
```
