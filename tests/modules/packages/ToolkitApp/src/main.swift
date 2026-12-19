// A library extending String and [Int] with public members, a generic protocol store,
// an enum, an operator and an open class; the client uses them beside its own extensions
import Toolkit
func fill<S: Store>(_ s: inout S, _ pairs: [(S.Key, S.Value)]) { for (k, v) in pairs { s.put(k, v) } }
var st = MemStore<String, Int>()
fill(&st, [("a", 1), ("b", 2)])
print(st.get("b") ?? -1, st.count)
for t in tokenize("3 + x * 4") {
    switch t {
    case .number(let n): print("num", n)
    case .word(let w): print("word", w)
    case .op(let c): print("op", c)
    }
}
print(tokenize("1 + 2", keepOps: false) == [.number(1), .number(2)])
print("hey".shout(), [1, 2, 3].total, [1, 2] <+> [10, 20])
final class Premium: Account {
    let tier: Int
    init(owner: String, tier: Int) { self.tier = tier; super.init(owner: owner, balance: 100) }
    override func fee() -> Int { 0 }
}
let accts: [Account] = [Account(owner: "x", balance: 10), Premium(owner: "y", tier: 2)]
for a in accts { print(a.owner, a.withdraw(10), a.balance) }
// the client's own extensions of the same standard types sit beside the library's
extension String {
    func whisper() -> String { lowercased() + "..." }
}
extension Array where Element == Int {
    var doubled: [Int] { map { $0 * 2 } }
}
print("HEY".whisper(), "ok".shout(), [3, 4].doubled.total)
var g = Grid(w: 2, h: 1, fill: 2.5)
g[0, 0] = 1
print(g.sum)
let shapes: [any Shape] = [Circle(r: 1), Circle(r: 2)]
print(shapes.map { $0.area }, totalArea([Circle(r: 1)]))
