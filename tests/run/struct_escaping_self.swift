// A closure that outlives a struct or enum method captures a copy of `self`, as Swift does:
// returned closures, `AnyIterator` bodies, implicit members, and later changes to the original
struct S {
    var x: Int
    func adder() -> (Int) -> Int { return { $0 + self.x } }
    func adder2() -> (Int) -> Int { { $0 + x } }
    func iter() -> AnyIterator<Int> { var i = 0; return AnyIterator { i += 1; return i <= 2 ? i + x : nil } }
}
var s = S(x: 10)
let add = s.adder()
s.x = 100
print(add(1), s.adder2()(2), Array(s.iter()))
struct Ring<Element> {
    private var buf: [Element]
    init(_ b: [Element]) { buf = b }
    subscript(i: Int) -> Element { buf[i % buf.count] }
    var count: Int { buf.count }
}
extension Ring: Sequence {
    func makeIterator() -> AnyIterator<Element> {
        var i = 0
        return AnyIterator { guard i < self.count else { return nil }; defer { i += 1 }; return self[i] }
    }
}
print(Array(Ring(["a", "b"])), Ring([1, 2, 3]).map { $0 * 2 })
enum Op {
    case add(Int), mul(Int)
    func fn() -> (Int) -> Int {
        return { v in
            switch self {
            case .add(let n): return v + n
            case .mul(let n): return v * n
            }
        }
    }
}
print([Op.add(2), .mul(3)].map { $0.fn()(5) })
