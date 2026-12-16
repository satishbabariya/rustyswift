// #138: double-quoted literals typed as Character from context
let scores: [Character: Int] = ["a": 1, "b": 3]
print(scores["b"]!)
let chars = Array("[x](y)")
print(chars.firstIndex(of: "]")!, chars[1...].firstIndex(of: "(")!, chars.contains("y"))
print(String(chars[1..<2]), String(chars[3...]))
let byFirst = Dictionary(grouping: ["apple", "avocado", "banana"], by: { $0.first! })
print(byFirst["a"]!, byFirst["c"] == nil)

// #145: ClosedRange and Range as types; contains on a range of a Comparable type
struct Version: Comparable {
    let major: Int
    let minor: Int
    static func < (a: Version, b: Version) -> Bool { (a.major, a.minor) < (b.major, b.minor) }
}
func within(_ r: ClosedRange<Int>, _ x: Int) -> Bool { r.contains(x) }
func before(_ r: Range<Int>, _ x: Int) -> Bool { x < r.lowerBound }
func count(_ r: ClosedRange<Int>) -> Int { within(r, 0) ? r.count - 1 : r.count }
let supported = Version(major: 1, minor: 2)...Version(major: 2, minor: 0)
print(supported.contains(Version(major: 1, minor: 5)), supported.contains(Version(major: 2, minor: 1)))
print(within(1...3, 2), within(1...3, 4), before(5..<9, 3), (0.0..<1.0).contains(1.0))
let r = -2...2
print(count(r), count(r), r.contains(0))
