// #192: `try!` / `try?` / `try` cover a member chain after a throwing initializer
enum ParseError: Error { case empty }
struct Name {
    var text: String
    init(parsing s: String) throws(ParseError) {
        if s.isEmpty { throw .empty }
        self = Name(text: s.uppercased())
    }
    init(text: String) { self.text = text }
}
final class Box {
    let v: Int
    init(_ v: Int) throws {
        if v < 0 { throw ParseError.empty }
        self.v = v
    }
}
func len(_ s: String) throws -> Int { try Name(parsing: s).text.count }
print(try! Name(parsing: "ann").text, try! Box(4).v)
print(try? Name(parsing: "").text, (try? Box(-1).v) == nil)
do {
    print(try len("abc"), try Box(2).v + 1)
    _ = try len("")
} catch {
    print("caught", error)
}

// #196: a double-quoted literal passed to a `Character` parameter
final class Counter {
    var text: String
    init(_ t: String) { text = t }
    func countLess(than c: Character) -> Int { text.filter { $0 < c }.count }
    static func isSep(_ c: Character) -> Bool { c == "," }
}
func countLess(than c: Character, in s: String) -> Int { s.filter { $0 < c }.count }
func pick(_ a: Character, or b: Character = "z") -> Character { a < b ? a : b }
extension String {
    func countBelow(_ c: Character) -> Int { filter { $0 < c }.count }
}
print(countLess(than: "i", in: "abcxyz"), Counter("hello").countLess(than: "i"), Counter.isSep(","))
print(pick("m"), pick("m", or: "a"), "abcxyz".countBelow("i"))

// #197: closure parameters typed from any element type
let doubled = ["q", "r"].map { $0 + $0 }
let words = ["hi", "yo"]
print(doubled, words.map { $0.count + 1 }, words.filter { $0.hasPrefix("h") }, words.map { w in w + w })
print(words.sorted { $0 + "a" > $1 + "a" }, words.reduce("") { $0 + $1 }, [1, 2].map { $0 + $0 })
