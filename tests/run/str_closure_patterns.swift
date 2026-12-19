// A closure over `Character`s passed to a Rust `str` method that takes a pattern (`find`,
// `trim_matches`, `matches`, `replace`, `splitn`, …) is a Rust `FnMut(char) -> bool`: each
// Unicode scalar is the `Character` the closure sees, so `Character`'s properties and `==` with a
// literal work. `split` with only a closure stays Swift's `split(whereSeparator:)` (#427)
let s = "  key=42; x , y-- "
print(s.find { $0.isNumber }, s.rfind { $0.isLetter })
print(s.trim_matches { $0.isWhitespace || $0 == "-" })
print("--a-b--".trim_start_matches { $0 == "-" }, "--a-b--".trim_end_matches { $0 == "-" })
// a `&str` the lowering does not type
let line = "\t  abc9  "
print(line.trim().find { $0.isNumber })
// captures
let sep: Character = ";"
print(s.find { $0 == sep })
let seps: Set<Character> = [";", ","]
print(s.split_terminator { seps.contains($0) }.map { String($0) })
var seen = 0
let at = s.find { c in
    seen += 1
    return c.isNumber
}
print(at, seen)
// with other arguments
print(s.splitn(2, { $0 == "=" }).map { String($0) })
print(s.replacen({ $0.isWhitespace }, "_", 3))
print(s.replace({ $0.isNumber }, "#"))
// counting and searching
print("héllo wörld".matches { !$0.isASCII }.count())
print("ABc".find { $0.isLowercase }, "ABc".find { $0.isUppercase })
print(s.rsplit_once { $0.isPunctuation })
print(s.starts_with { $0.isWhitespace }, s.ends_with { $0 == "y" })
print(s.strip_prefix { $0.isWhitespace })
// an explicitly typed parameter: a `Character`, or a `Unicode.Scalar` (Rust's `char`)
print(s.find { (c: Character) in c == "=" }, s.find { (c: Unicode.Scalar) in c == "=" })
// Swift's `split(whereSeparator:)` drops the empty pieces
print(",,a,b;c,,".split { $0 == ";" || $0 == "," }.map { String($0) })
