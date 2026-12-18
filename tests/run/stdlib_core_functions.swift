// `min`, `max`, `sqrt`, `pow`, `floor` and `ceil` come from `stdlib/` (written in RustySwift, the
// crate `rustyswift_core`), not from the Rust runtime.
struct Version: Comparable {
    var major: Int
    var tag: String
    static func < (a: Version, b: Version) -> Bool { a.major < b.major }
}

print(min(3, 1), max(3, 1))
print(min(1.5, -1.0), max(2.5, 2.25))
print(min("pear", "apple"), max("pear", "apple"))
print(min(3, 1, 2), max(3, 9, 2))
print(min(3.5, 1.5, 2.0, 0.5), max("b", "a", "d", "c"))
// equal values: `min` returns the first, `max` the last
let a = Version(major: 1, tag: "a")
let b = Version(major: 1, tag: "b")
let c = Version(major: 1, tag: "c")
print(min(a, b).tag, max(a, b).tag, min(a, b, c).tag, max(a, b, c).tag)
print(Swift.min(4, 2), Swift.max(4, 2))
print(sqrt(9.0), pow(2.0, 10.0), floor(1.7), ceil(1.2), floor(-1.5), ceil(-1.5))
let xs = [4, 8, 1, 9]
var lo = Int.max
var hi = Int.min
for x in xs {
    lo = min(lo, x)
    hi = max(hi, x)
}
print(lo, hi)
