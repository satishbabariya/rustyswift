// Trailing-closure labels (#26), [T]() (#27), Array concatenation (#29), reduce(into:),
// Optional promotion in ternaries/comparisons (#28), rounding rules and min/max arity (#23).
var xs = [3, 1, 2]
print(xs.sorted { $0 > $1 })
print(xs.first { $0 < 3 }!)
print(xs.contains { $0 == 2 })
print(xs.max { $0 < $1 }!)
xs.removeAll { $0 == 1 }
print(xs)
var m = ["a": 1]
m.merge(["a": 2, "b": 3]) { $0 + $1 }
print(m["a"]!, m["b"]!)
let g = Dictionary(grouping: [1, 2, 3, 4]) { $0 % 2 }
print(g[0]!)
let a = "ab"
var s = "x"
s += a
s += "\(1)"
let t = s + "!" + a
print(t)
var xs = [1, 2]
xs += [3]
let ys = [0] + xs + [4]
print(ys)
func f<T>(_ v: [T]) -> [T] { v + v }
print(f([1]))
let c: Character = "c"
print("ab" + String(c), s + "\(c)")
let total2 = [1, 2, 3, 4].reduce(into: 0) { $0 += $1 }
let e = [1, 2, 3].reduce(into: [Int]()) { acc, x in acc.append(x * 2) }
let w = ["a", "b", "a"].reduce(into: [String: Int]()) { $0[$1, default: 0] += 1 }
print(total2, e, w["a"]!)
func orNil(_ s: String) -> String? { s.isEmpty ? nil : s }
print(orNil("a")!, orNil("") == nil)
var ints = [Int]()
ints.append(1)
let empty = [String: Int]()
let three = [Int](1...3)
print(ints, empty.isEmpty, three)
indirect enum List<T> { case empty; case node(T, List<T>)
    func toArray() -> [T] {
        switch self {
        case .empty: return []
        case let .node(h, t): return [h] + t.toArray()
        }
    }
}
print(List<Int>.empty.toArray().isEmpty, List.node(1, .node(2, .empty)).toArray())
print((3.7).rounded(.down), (-3.2).rounded(.up), min(3, 1, 2), max(1, 5, 2, 4))
var r = 2.5
r.round()
let half: Double = 9.0.squareRoot() * 2
print(r, half)
let text = "42"
print(Int(text)!, text)
let cutoff: Int? = 3
let pick = 2 > 1 ? 4 : nil
print(cutoff == 3, pick!)
