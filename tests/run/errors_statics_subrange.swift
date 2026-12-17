// #193: an error printed through `any Error` uses its Swift description
struct Oops: Error {
    let code: Int
    let msg: String
}
enum E: Error { case bad(Int), plain }
struct Described: Error, CustomStringConvertible {
    var description: String { "described!" }
}
func fail(_ i: Int) throws {
    switch i {
    case 0: throw Oops(code: 1, msg: "x")
    case 1: throw E.bad(i)
    case 2: throw E.plain
    default: throw Described()
    }
}
for i in 0...3 {
    do { try fail(i) } catch { print(error, "|", "caught \(error)") }
}

// #194: an unannotated optional static compares with an implicit member
enum Color: Int {
    case red = 1, green
    static let fav = Color(rawValue: 2)
    static let missing = Color(rawValue: 9)
}
struct Theme {
    static let accent = Color(rawValue: 1)
    static let names = ["a", "b"].map { $0.uppercased() }
}
print(Color.fav == .green, Color.missing == .red, Color.missing == nil, Theme.accent != .green, Theme.names)

// #195: removeSubrange / replaceSubrange
var xs = [1, 2, 3, 4, 5]
xs.removeSubrange(1..<3)
print(xs)
xs.removeSubrange(0...0)
print(xs)
xs.replaceSubrange(0..<1, with: [7, 8, 9])
print(xs)
let r = 1...2
xs.replaceSubrange(r, with: [0])
print(xs, r)
var names = ["a", "b", "c"]
names.replaceSubrange(1..<2, with: ["x", "y"])
names.removeSubrange(0..<0)
print(names)
