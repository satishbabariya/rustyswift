# Strings and characters

A `String` is Rust's `String`: an owned, growable buffer of UTF-8. The runtime gives it Swift's API
and, for the most part, Swift's Unicode semantics: a string is a sequence of **extended grapheme
clusters** (what a reader perceives as characters), and text is compared by **canonical
equivalence**.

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

**Equality is not canonical yet.** `==` on two strings compares their bytes today, so the two
spellings of `café` are different with `==` (Swift says they are equal). `switch` and other
patterns already compare canonically. Normalize both sides when it matters
([issue #15](https://github.com/satishbabariya/rustyswift/issues/15)):

```swift
let a = "caf\u{E9}"
let b = "cafe\u{301}"
print(a == b)
print(a.precomposedStringWithCanonicalMapping == b.precomposedStringWithCanonicalMapping)
switch b {
case "caf\u{E9}": print("matched canonically")
default: print("no match")
}
```

```output
false
true
matched canonically
```

`Dictionary` and `Set` keys of type `String` are compared byte for byte (as in Rust), so the two
spellings are two different keys. `Character` keys are canonical.

## Common methods

```swift
let s = "Hello, Ada!"
print(s.isEmpty, s.count)
print(s.lowercased(), s.uppercased())
print(s.hasPrefix("Hello"), s.hasSuffix("!"), s.contains("Ada"))
print(s.prefix(5), s.suffix(4), s.dropFirst(7), s.dropLast(1))
print("a,b,,c".split(separator: ","), "one two".components(separatedBy: " "))
print(s.replacingOccurrences(of: "Ada", with: "Grace"))
print(String(s.reversed()))
print(Int("42")! + 1, Int("4x") == nil)
```

```output
false 11
hello, ada! HELLO, ADA!
true true true
Hello Ada! Ada! Hello, Ada
["a", "b", "c"] ["one", "two"]
Hello, Grace!
!adA ,olleH
43 true
```

## Characters

A `Character` holds one character. Character literals use double quotes where a `Character` is
expected, or single quotes (`'x'`, a tswift addition).

```swift
let c: Character = "7"
let d: Character = 'x'
print(c.isNumber, c.wholeNumberValue!, d.isLetter, d.asciiValue!, d.uppercased())
```

```output
true 7 true 120 X
```

Today the compiler still represents a `Character` as a Rust `char`, which is one Unicode
*scalar*: a single-scalar character like `"é"` (U+00E9) works, but a multi-scalar cluster such as
`"🇨🇭"` cannot be a `Character` literal yet. The runtime already has a grapheme-cluster
`Character` type, and the lowering is moving to it
([issue #15](https://github.com/satishbabariya/rustyswift/issues/15)).

```swift,fail
let flag: Character = "🇨🇭"
```

```error
expected `Character`, found `String`
```

## Iterating over characters

`for c in s` does not compile yet ([issue #25](https://github.com/satishbabariya/rustyswift/issues/25)).
The collection methods already iterate by grapheme cluster:

```swift
let word = "héllo"
for (i, c) in word.enumerated() where i < 2 {
    print(i, c)
}
word.forEach { c in print(c, terminator: "|") }
print()
print(word.map { $0 }, word.filter { $0 != "l" })
```

```output
0 h
1 é
h|é|l|l|o|
["h", "é", "l", "l", "o"] héo
```

This is the planned form:

```swift,ignore
for c in "héllo" {
    print(c)
}
let letters = Array("abc")
```

## Indices

Swift's `String.Index` API (`startIndex`, `index(after:)`, `s[i]`) is not available
([issue #30](https://github.com/satishbabariya/rustyswift/issues/30)). Integer offsets work where
the runtime provides them: `prefix(n)`, `dropFirst(n)`, and `firstIndex(of:)`, which returns an
`Int` (a count of characters) instead of a `String.Index`. A string cannot be subscripted with an
`Int`, as in Swift.

```swift
let s = "hello"
let i = s.firstIndex(of: "l")!
print(i, s.prefix(i), s.dropFirst(i))
```

```output
2 he llo
```

## Views

`utf8`, `utf16` and `unicodeScalars` are arrays of the code units or scalars (Swift's are lazy
views). `precomposedStringWithCanonicalMapping` and `decomposedStringWithCanonicalMapping` give
NFC and NFD.

```swift
print("ab".utf8, "é".unicodeScalars.count, "e\u{301}".decomposedStringWithCanonicalMapping.count)
```

```output
[97, 98] 1 1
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
