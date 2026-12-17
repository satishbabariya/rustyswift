// The Foundation-style string subset of the runtime: CharacterSet, trimmingCharacters(in:),
// components(separatedBy:) with a set, capitalized, padding, range(of:), String(format:) (#278).
// All of it is deprecated in favor of Rust std (#427); each use warns and names the replacement.
// warning: use of deprecated method `trimmingCharacters(in:)`: use Rust's `trim()`
// warning: use of deprecated struct `CharacterSet`: test each `Unicode.Scalar` with Rust's methods
// warning: use of deprecated method `components(separatedBy:)`: use Rust's `split(_:)`
// warning: use of deprecated method `capitalized`
// warning: use of deprecated method `padding(toLength:withPad:startingAt:)`
// warning: use of deprecated method `range(of:)`: use `firstRange(of:)`, or Rust's `find(_:)`
// warning: use of deprecated method `replacingOccurrences(of:with:)`: use `replacing(_:with:)`
// warning: use of deprecated initializer `String(format:)`: use a format spec in the interpolation
// warning: --> tests/run/foundation_strings.swift:16:16
import Foundation

let raw = "  Hello, World! \n"
let line = raw.trimmingCharacters(in: .whitespacesAndNewlines)
print("[\(line)]")
print("[\(raw.trimmingCharacters(in: .whitespaces))]".count)
print("a1b22c".components(separatedBy: CharacterSet.decimalDigits))
print("one two  three".components(separatedBy: .whitespaces))
print("a,b;c".components(separatedBy: CharacterSet(charactersIn: ",;")))
let digits = CharacterSet.decimalDigits
print(digits.contains("7"), digits.contains("x"))
let ident = CharacterSet.letters.union(.decimalDigits)
print("ab1".unicodeScalars.allSatisfy { ident.contains($0) }, "a-b".unicodeScalars.allSatisfy { ident.contains($0) })
print(digits.inverted.contains("x"))
let punct: CharacterSet = .punctuationCharacters
print("hi!".trimmingCharacters(in: punct))
print("hello wORLD".capitalized)
print("ab".padding(toLength: 5, withPad: ".", startingAt: 0) + "|")
let s = "hello"
if let r = s.range(of: "ll") { print(s[r]) }
print(s.range(of: "zz") == nil)
let n = 42
let name = "Ada"
print(String(format: "%d %s %.2f %05d %x", 3, name, 1.5, n, 255))
print(String(format: "%-6s|%6.1f|", "ab", 3.14159))
let price = 9.5
let msg = String(format: "Total: %.2f", price)
print(msg, msg.count, name)
print(s.hasPrefix("he"), s.hasSuffix("lo"), s.uppercased(), s.contains("ell"), s.replacingOccurrences(of: "l", with: "L"))

let set = CharacterSet(charactersIn: "-_")
let a = "-a-".trimmingCharacters(in: set)
let b = "x_y".components(separatedBy: set)
let c = set.union(set)
print(a, b, c.contains("_"))
func clean(_ s: String, _ cs: CharacterSet) -> String { s.trimmingCharacters(in: cs) }
print(clean("..x..", CharacterSet(charactersIn: ".")))
struct Tok { var skip: CharacterSet = .whitespaces }
let t = Tok()
print(" q ".trimmingCharacters(in: t.skip))

enum Kind { case letters, symbols }
let k: Kind = .letters
func show(_ k: Kind) -> String { k == .letters ? "L" : "S" }
print("kind", show(.symbols), show(k), " a ".trimmingCharacters(in: .whitespaces))
print(String(format: "%3d|%-3d|%+.1e|%g|%%|%c", 7, 7, 1234.5, 0.5, 65))
let rows = [("apples", 3, 1.25), ("kiwis", 12, 0.5)]
for (item, qty, unit) in rows {
    print(String(format: "%-8s%4d x %6.2f", item, qty, unit))
}
