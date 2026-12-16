// #130: Result(catching:), Result<T, E>.success, Result<T, Error>
enum NetError: Error { case timeout, refused(Int) }
func load(_ ok: Bool) throws -> Int {
    if ok { return 1 }
    throw NetError.timeout
}
let r1 = Result { try load(true) }
print(r1)
switch Result(catching: { try load(false) }) {
case .success(let v): print("ok", v)
case .failure(let e): print("err", e)
}
print(Result<Int, NetError>.success(99), Result<Int, NetError>.failure(.refused(7)))
let r3: Result<Int, any Error> = .failure(NetError.refused(3))
print(r3)
func fetch(_ n: Int) -> Result<Int, Error> {
    if n < 0 { return .failure(NetError.timeout) }
    return .success(n * 2)
}
for n in [2, -1] {
    if case .success(let v) = fetch(n) { print("got", v) } else { print("no value for", n) }
}
print(try? fetch(5).get(), try? fetch(-5).get())

// #153: OptionSet
struct Style: OptionSet {
    let rawValue: UInt8
    static let bold = Style(rawValue: 1)
    static let italic = Style(rawValue: 2)
    static let underline = Style(rawValue: 4)
    static let emphasis: Style = [.bold, .italic]
}
var s: Style = []
print(s.isEmpty, s)
let (inserted, _) = s.insert(.bold)
let (again, _) = s.insert(.bold)
print(inserted, again, s.rawValue)
s.formUnion(.underline)
let t = s.union(.italic)
print(t.rawValue, t == [.bold, .italic, .underline], t.symmetricDifference(.emphasis).rawValue)
print(s.remove(.italic) == nil, s.remove(.bold) == .bold, s.rawValue)
print(s.update(with: .underline) == .underline, Style.emphasis.subtracting(.bold) == .italic)
print(t.isSuperset(of: .emphasis), Style.emphasis.isSubset(of: t), s.isDisjoint(with: .emphasis))
var seen: Set<Style> = [.bold, .emphasis, [.italic, .bold]]
print(seen.count, seen.contains(.emphasis))

// implicit members of a struct
struct Point {
    var x: Int
    static let origin = Point(x: 0)
    static func at(_ x: Int) -> Point { Point(x: x) }
}
func show(_ p: Point) { print("x =", p.x) }
show(.origin)
show(.at(5))
let q: Point = .at(-1)
print(q.x)
