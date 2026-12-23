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

## Formatting with a width or precision

An interpolation can take a format: `"\(x, format: ".2")"`. `String(x, format: ".2")` is the same
as a function call. The format is Rust's format spec, the part after the colon in
`format!("{:>8.2}", x)`: a fill and alignment (`<`, `>`, `^`), a sign (`+`), `#`, `0`, a width, a
precision, and a kind (`x`, `X`, `o`, `b`, `e`, `E`).

```swift
let price = 9.5
let name = "Ada"
print("Total: \(price, format: ".2")")
print("[\(name, format: "<6")][\(name, format: ">6")][\(name, format: "*^7")]")
print("\(42, format: "05") \(255, format: "x") \(255, format: "#X") \(5, format: "b")")
print("\(1234.5, format: ".2e") \(7, format: "+")")
for (item, qty, unit) in [("apples", 3, 1.25), ("kiwis", 12, 0.5)] {
    print("\(item, format: "<8")\(qty, format: ">4") x \(unit, format: ">6.2")")
}
print(String(3.14159, format: ".3"))
```

```output
Total: 9.50
[Ada   ][   Ada][**Ada**]
00042 ff 0xFF 101
1.23e3 +7
apples     3 x   1.25
kiwis     12 x   0.50
3.142
```

The value is printed with Rust's formatting (`Display`), which differs from `print` in one way: a
`Double` with no fractional part and no precision prints without `.0` (`"\(1.0, format: ">4")"` is
`"   1"`). A value must conform to `CustomStringConvertible` (`Display`): an optional cannot be
formatted. The format must be a string literal.

A width or precision can come from an `Int` variable, named in the spec with a `$` as in Rust
(`"<width$"`, `".digits$"`):

```swift
let width = 8
let digits = 1
print("[\("Ada", format: ">width$")][\(2.25, format: "<width$.digits$")]")
```

```output
[     Ada][2.2     ]
```

Rust's formatting macros can be called directly too ([Rust macros](rust-interop.md#rust-macros)):
`#format` returns a `String`, and `#write`/`#writeln` append to one (with
`import std.fmt.Write`). Their format string is Rust's, `{}` placeholders included:

```swift
import std.fmt.Write

var report = String()
for (item, qty) in [("apples", 3), ("kiwis", 12)] {
    _ = #writeln(&report, "{item:<8}{qty:>4}")
}
print(report, terminator: "")
print(#format("{:08.3}|{:+}|{:#b}", 3.14159, 7, 5))
```

```output
apples     3
kiwis     12
0003.142|+7|0b101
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
its methods and functions such as `std.primitive.char.is_numeric` work as patterns, and so does a
closure over the string's `Character`s: `s.find { $0.isNumber }`,
`s.trim_matches { $0 == "," || $0.isWhitespace }`. Rust searches one Unicode scalar at a time, so
the closure sees each scalar as a `Character`. (`s.split { … }` with only a closure is Swift's
`split(whereSeparator:)`, which drops empty pieces.) Rust counts
bytes: `find` returns a byte offset, not a `String.Index`. A string literal passed to a Rust
method that takes a pattern (`split`, `find`, `replace`, `starts_with`, `trim_matches`, …) is a
Rust `&str`, and a `String` passed to one, or to any Rust method or function that takes a `&str`
(`push_str`, `HashMap.get`, `std.path.Path.new(dir)`), is lent to it: `s.split(sep)` needs no
`borrow`. A Rust method or function that takes a `String` (`names.push(name)`) still gets it by
value. A lent temporary lives as long as the statement's bindings, so
`let parts = s.split("\(sep)")` and `let t = "  x ".trim()` can be used later.

```swift
let line = "  x=1; y=22 \n"
print("[" + line.trim() + "]")
let sep = "; "
let fields = line.trim().split(sep).map { String($0) }
print(fields, line.find("y"))
print("a1b22c".split(std.primitive.char.is_numeric).map { String($0) })
print("--a,b--".trim_matches { $0 == "-" || $0 == "," }, line.find { $0.isNumber })
```

```output
[x=1; y=22]
["x=1", "y=22"] Optional(7)
["a", "b", "", "c"]
a,b Optional(4)
```

An integer range always counts characters, as `String.Index` does. To slice by byte offsets,
such as those `find` and `len` return (`UInt`), label the range `bytes:`. A byte offset inside a
multi-byte character traps. A range of `UInt`s without the label is a compile error, so the same
code never slices by characters for one integer type and by bytes for another:

```swift
let line = "INFO http GET /users"
let at = line.find("http").unwrap() + 4
print(line[bytes: at...], "|", line[bytes: ..<line.find(" ").unwrap()], "|", line[5..<9])
```

```output
 GET /users | INFO | http
```

### Coming from Foundation

RustySwift has no Foundation: Rust's std is the standard library
([#427](https://github.com/satishbabariya/rustyswift/issues/427)), and `import Foundation` is
accepted and ignored. Foundation's string APIs (`trimmingCharacters(in:)`, `CharacterSet`,
`components(separatedBy:)`, `capitalized`, `padding(toLength:withPad:startingAt:)`, `range(of:)`,
`replacingOccurrences(of:with:)` and `String(format:)`) are not available.
Where Swift's standard library has the operation, its name is listed first; the Rust std
spelling follows. A `Unicode.Scalar` is Rust's `char`, so Rust's `char` tests
(`std.primitive.char.is_whitespace`, `is_numeric`, …) and lists of scalars work as patterns.

| Foundation | replacement |
|---|---|
| `s.trimmingCharacters(in: .whitespacesAndNewlines)` | `s.trim()` |
| `s.trimmingCharacters(in: set)` | `s.trim_matches(test)`, with `test` a `Unicode.Scalar` test or `scalars.as_slice()` |
| `s.components(separatedBy: ",")` | `s.split(separator: ",", omittingEmptySubsequences: false)`, or Rust's `s.split(",").map { String($0) }` |
| `s.components(separatedBy: set)` | `s.split(test).map { String($0) }` |
| `CharacterSet.whitespaces`, `.whitespacesAndNewlines` | `std.primitive.char.is_whitespace`, or a `[Unicode.Scalar]` list |
| `.decimalDigits`, `.letters`, `.alphanumerics` | `std.primitive.char.is_numeric`, `is_alphabetic`, `is_alphanumeric` |
| `.uppercaseLetters`, `.lowercaseLetters`, `.controlCharacters` | `std.primitive.char.is_uppercase`, `is_lowercase`, `is_control` |
| `.punctuationCharacters`, `.symbols` | `c.is_ascii_punctuation()` (std has no Unicode punctuation category) |
| `CharacterSet(charactersIn: ",;")` | `let seps: [Unicode.Scalar] = [",", ";"]`, used as `seps.as_slice()` |
| `set.contains(c)`, `union`, `inverted` | a `(Unicode.Scalar) -> Bool` function using `||` and `!` |
| `s.capitalized` | `s.split(separator: " ").map { $0.prefix(1).uppercased() + $0.dropFirst().lowercased() }.joined(separator: " ")` |
| `s.padding(toLength: n, withPad: " ", startingAt: 0)` | `"\(s, format: "<8")"` pads to 8; `String((s + String(repeating: " ", count: n)).prefix(n))` also truncates |
| `s.range(of: "ll")` | `s.firstRange(of: "ll")`, or Rust's `s.find("ll")` (a byte offset) |
| `s.replacingOccurrences(of: "a", with: "b")` | `s.replacing("a", with: "b")`, or Rust's `s.replace("a", "b")` |
| `String(format: "%.2f", x)` | `"\(x, format: ".2")"` or `String(x, format: ".2")`: Rust's format spec ([above](#formatting-with-a-width-or-precision)) |

```swift
let raw = "  Hello, World! \n"
print("[" + raw.trim() + "]")
print("a1b22c".split(std.primitive.char.is_numeric).map { String($0) })
let seps: [Unicode.Scalar] = [",", ";"]
let text = "a,b;c"
print(text.split(seps.as_slice()).map { String($0) })
func isIdent(_ c: Unicode.Scalar) -> Bool { c.is_alphanumeric() || c == "_" }
print("x_1".chars().all(isIdent))
let words = "hello wORLD"
print(words.split(separator: " ").map { $0.prefix(1).uppercased() + $0.dropFirst().lowercased() }.joined(separator: " "))
let s = "hello"
if let r = s.firstRange(of: "ll") {
    print(s[r])
}
print(String((s + String(repeating: ".", count: 8)).prefix(8)) + "|")
```

```output
[Hello, World!]
["a", "b", "", "c"]
["a", "b", "c"]
true
Hello World
ll
hello...|
```

Rust's methods count bytes and match `Unicode.Scalar`s, where Foundation counts
UTF-16 code units. The Swift spellings (`split(separator:)`, `firstRange(of:)`, `count`) keep
`Character` semantics.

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

A string is compared, Character by Character, with any other sequence of Characters (a `String`, a
`Substring`, an `Array` of `Character`s) by `elementsEqual(_:)`, `starts(with:)` and
`lexicographicallyPrecedes(_:)`, and their `by:` forms:

```swift
let word = "héllo"
let letters: [Character] = ["h", "é"]
print(word.elementsEqual("he\u{301}llo"), word.starts(with: letters), letters.starts(with: "hé"))
print("apple".lexicographicallyPrecedes("apricot"), word.dropFirst().elementsEqual("éllo"))
print(word.elementsEqual("HÉLLO", by: { $0.lowercased() == $1.lowercased() }))
```

```output
true true true
true true
true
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
