let a: [Int] = .init(repeating: 0, count: 3)
print(a)
struct S { var c: [String]; init() { c = .init(repeating: "x", count: 2) } }
print(S().c)
struct G<T> { var c: [T]; init(f: T) { c = .init(repeating: f, count: 2) } }
print(G(f: 1).c)
var d: [String: Int] = .init(); d["a"] = 1; print(d)
typealias Row = [Int]
let r = Row(repeating: 7, count: 2); print(r)
struct Box { var items: [String: [Int]] = .init(); var opt: [Int]? = .init(repeating: 1, count: 1) }
var b = Box(); b.items["k"] = [1]; print(b.items, b.opt!)
func take(_ x: [Double]) { print(x) }
take(.init(repeating: 0.5, count: 2))
