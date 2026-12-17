# Foundation-style string APIs (deprecated)

RustySwift has no Foundation: Rust's std is the standard library
([#427](https://github.com/satishbabariya/rustyswift/issues/427)). `import Foundation` is accepted
and ignored. The runtime still has the Foundation-style string APIs listed on this page, but they
are **deprecated** and will be removed. Each use gets a warning that names the replacement:

```text
warning: use of deprecated method `trimmingCharacters(in:)`: use Rust's `trim()`, or `trim_matches(_:)` with a `Unicode.Scalar` test such as `std.primitive.char.is_whitespace`
 --> main.swift:2:9
  |
2 | print(s.trimmingCharacters(in: .whitespaces))
  |         ^^^^^^^^^^^^^^^^^^
  |
  = note: `@allow(deprecated)` on a declaration silences this warning inside it
```

`@allow(deprecated)` on a function, method or type silences the warning inside it, and
`-A deprecated` silences it for the whole program.

## Replacements

Where Swift's standard library has the operation, its name is listed first; the Rust std
spelling follows. A `Unicode.Scalar` is Rust's `char`, so Rust's `char` tests
(`std.primitive.char.is_whitespace`, `is_numeric`, …) and lists of scalars work as patterns.

| deprecated | replacement |
|---|---|
| `s.trimmingCharacters(in: .whitespacesAndNewlines)` | `s.trim()` |
| `s.trimmingCharacters(in: set)` | `s.trim_matches(test)`, with `test` a `Unicode.Scalar` test or `scalars.as_slice()` |
| `s.components(separatedBy: ",")` | `s.split(separator: ",", omittingEmptySubsequences: false)`, or Rust's `s.split(borrow ",").map { String($0) }` |
| `s.components(separatedBy: set)` | `s.split(test).map { String($0) }` |
| `CharacterSet.whitespaces`, `.whitespacesAndNewlines` | `std.primitive.char.is_whitespace`, or a `[Unicode.Scalar]` list |
| `.decimalDigits`, `.letters`, `.alphanumerics` | `std.primitive.char.is_numeric`, `is_alphabetic`, `is_alphanumeric` |
| `.uppercaseLetters`, `.lowercaseLetters`, `.controlCharacters` | `std.primitive.char.is_uppercase`, `is_lowercase`, `is_control` |
| `.punctuationCharacters`, `.symbols` | `c.is_ascii_punctuation()` (std has no Unicode punctuation category) |
| `CharacterSet(charactersIn: ",;")` | `let seps: [Unicode.Scalar] = [",", ";"]`, used as `seps.as_slice()` |
| `set.contains(c)`, `union`, `inverted` | a `(Unicode.Scalar) -> Bool` function using `||` and `!` |
| `s.capitalized` | `s.split(separator: " ").map { $0.prefix(1).uppercased() + $0.dropFirst().lowercased() }.joined(separator: " ")` |
| `s.padding(toLength: n, withPad: " ", startingAt: 0)` | `"\(s, format: "<8")"` pads to 8; `String((s + String(repeating: " ", count: n)).prefix(n))` also truncates |
| `s.range(of: "ll")` | `s.firstRange(of: "ll")`, or Rust's `s.find(borrow "ll")` (a byte offset) |
| `s.replacingOccurrences(of: "a", with: "b")` | `s.replacing("a", with: "b")`, or Rust's `s.replace(borrow "a", borrow "b")` |
| `String(format: "%.2f", x)` | `"\(x, format: ".2")"` or `String(x, format: ".2")`: Rust's format spec ([Strings](strings.md#formatting-with-a-width-or-precision)) |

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

Rust's methods count bytes and match `Unicode.Scalar`s, where the Foundation-style APIs counted
`Character`s. The Swift spellings (`split(separator:)`, `firstRange(of:)`, `count`) keep
`Character` semantics.

## The deprecated APIs

| API | notes |
|---|---|
| `CharacterSet.whitespaces`, `.newlines`, `.whitespacesAndNewlines` | spaces and tabs; line and paragraph separators |
| `CharacterSet.decimalDigits`, `.letters`, `.alphanumerics` | Unicode digits and letters |
| `CharacterSet.uppercaseLetters`, `.lowercaseLetters` | |
| `CharacterSet.punctuationCharacters`, `.symbols`, `.controlCharacters` | |
| `CharacterSet(charactersIn: "…")` | the scalars of a string |
| `set.contains(scalar)`, `set.union(other)`, `set.inverted` | |
| `s.trimmingCharacters(in: set)` | |
| `s.components(separatedBy: set)` | also `components(separatedBy: "text")` |
| `s.capitalized` | each word's first letter uppercased, the rest lowercased |
| `s.padding(toLength:withPad:startingAt:)` | pads or truncates |
| `s.range(of: "text")` | an optional range of the string's indices; `nil` for empty text |
| `s.replacingOccurrences(of:with:)` | |
| `String(format: "…", args…)` | see below |

`s.contains("text")`, `s.hasPrefix(_:)`, `s.hasSuffix(_:)`, `s.lowercased()` and `s.uppercased()`
are Swift's standard library, not Foundation, and are not deprecated.

## `String(format:)`

`String(format:)` takes C-style conversions, each with optional flags (`-`, `+`, `0`, space, `#`), a
width and a precision:

- `%d` and `%i`: integers;
- `%u`, `%x`, `%X`, `%o`: unsigned, hexadecimal and octal;
- `%f`, `%e`, `%g` and their uppercase forms: floating point;
- `%s` and `%@`: text;
- `%c`: a character code;
- `%%`: a percent sign.

Length modifiers (`%ld`, `%lld`) are accepted and ignored, because every integer is 64-bit.

## Differences from Foundation

- **Counting.** Lengths and offsets (`padding(toLength:)`, `range(of:)`) count `Character`s, like
  the rest of RustySwift's `String`. Foundation counts UTF-16 code units. The results differ only for
  text outside the Basic Multilingual Plane, such as emoji.
- **Character sets.** A set contains Unicode scalars. A `Character` is trimmed or split on when all
  of its scalars are in the set.
- **Unicode categories.** `decimalDigits` covers ASCII and the common scripts' digits.
  `punctuationCharacters` and `symbols` follow the Unicode categories for ASCII, Latin-1 and general
  punctuation, but not every script.
- **`String(format:)` errors.** A missing or mismatched argument, or an unsupported conversion
  (positional `%1$d`, `*` widths), stops the program with an error. Foundation's behavior in these
  cases is undefined.
