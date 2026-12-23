// `try` over an expression that calls no throwing function is a warning, as in Swift, and the
// program runs: the value is used as it is (`try?` makes it optional, `try!` is the value).
// warning: no calls to throwing functions occur within 'try' expression
struct Point {
    var x: Int
    var y: Int
    func sum() -> Int { x + y }
}

final class Counter {
    var n = 0
    init(start: Int) { n = start }
    func next() -> Int { n += 1; return n }
}

func double(_ x: Int) -> Int { x * 2 }
func lookup(_ k: Int) -> String? { k > 0 ? "k\(k)" : nil }

enum E: Error { case bad }
func check(_ x: Int) throws -> Int {
    if x < 0 { throw E.bad }
    return try double(x) + 1
}

let a = try double(2)
let b = try? double(3)
let c = try! Point(x: 1, y: 2).sum()
let d = try? lookup(4)
let e = try? lookup(-1)
let counter = Counter(start: 10)
let f = try counter.next() + double(1)
let g = try "v\(double(5))"
print(a, b as Any, c, d as Any, e as Any, f, g)
print(try check(4), (try? check(-1)) as Any)
let xs = [3, 1, 2]
let ys = try xs.map { double($0) }
let zs = try xs.filter { $0 > 1 }.sorted(by: <)
print(ys, zs)
do {
    let h = try double(7)
    print("in do", h)
    _ = try check(-2)
} catch {
    print("caught", error)
}
