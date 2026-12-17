# Foundation-style string APIs

RustySwift has no Foundation. `import Foundation` is accepted and ignored. The runtime does provide the
string APIs that Swift programs most often take from Foundation, without depending on it. This page
lists everything that is supported. Anything else from Foundation (`Date`, `URL`, `NumberFormatter`,
`NSRegularExpression`, `Scanner`, `Data`) is not available.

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
| `s.contains("text")`, `s.hasPrefix(_:)`, `s.hasSuffix(_:)` | standard library in Swift, listed for completeness |
| `s.lowercased()`, `s.uppercased()` | |
| `String(format: "…", args…)` | see below |

```swift
let raw = "  Hello, World! \n"
print("[" + raw.trimmingCharacters(in: .whitespacesAndNewlines) + "]")
print("a1b22c".components(separatedBy: .decimalDigits))
print("a,b;c".components(separatedBy: CharacterSet(charactersIn: ",;")))
let ident = CharacterSet.letters.union(.decimalDigits)
print("x1".unicodeScalars.allSatisfy { ident.contains($0) })
print("hello wORLD".capitalized, "ab".padding(toLength: 5, withPad: ".", startingAt: 0))
let s = "hello"
if let r = s.range(of: "ll") {
    print(s[r])
}
```

```output
[Hello, World!]
["a", "b", "", "c"]
["a", "b", "c"]
true
Hello World ab...
ll
```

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

```swift
let name = "Ada"
print(String(format: "%d %s %.2f %05d %x", 3, name, 1.5, 42, 255))
for (item, qty, price) in [("apples", 3, 1.25), ("kiwis", 12, 0.5)] {
    print(String(format: "%-8s%4d x %6.2f", item, qty, price))
}
```

```output
3 Ada 1.50 00042 ff
apples     3 x   1.25
kiwis     12 x   0.50
```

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
