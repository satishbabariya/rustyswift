extension Collection {
    func chunked(_ n: Int) -> [SubSequence] {
        var out: [SubSequence] = []; var i = startIndex
        while i != endIndex { let j = index(i, offsetBy: n, limitedBy: endIndex) ?? endIndex; out.append(self[i..<j]); i = j }
        return out
    }
}
let c = "abcdefg".chunked(2)
print(c)
print(c.map(String.init))
struct V: Equatable { var x: Double
    static let zero = V(x: 0)
    static func + (a: V, b: V) -> V { V(x: a.x + b.x) }
    static func * (a: V, k: Double) -> V { V(x: a.x * k) } }
let ps = [V(x: 1), V(x: 2)]
let a: V = ps.reduce(.zero) { $0 + $1 }
let b = ps.reduce(.zero) { $0 + $1 * 2 }
let cv: V = ps.reduce(.zero) { $0 + $1 } * 0.5
print(a, b, cv)
