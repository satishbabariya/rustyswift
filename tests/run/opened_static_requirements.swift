// an 'any P' opened for a generic parameter whose static requirements and initializers the callee calls
protocol Maker {
    static func make() -> Self
    static var kind: String { get }
    init(v: Int)
    var v: Int { get }
}
struct M: Maker { var v: Int; static func make() -> M { M(v: 2) }; static var kind: String { "M" }; init(v: Int) { self.v = v } }
struct K: Maker { var v: Int; static func make() -> K { K(v: 7) }; static var kind: String { "K" }; init(v: Int) { self.v = v * 10 } }
func remake<T: Maker>(_ x: T) -> Int { let y: T = T.make(); return y.v + x.v }
func describe<T: Maker>(_ x: T) -> String { let z: T = T(v: x.v); return "\(T.kind) \(z.v)" }
let ms: [any Maker] = [M(v: 1), K(v: 3)]
for m in ms { print(remake(m), describe(m)) }
protocol Shelf {
    associatedtype Item
    static func empty() -> Self
    static var label: String { get }
    init(items: [Item])
    var items: [Item] { get }
    func first() -> Item?
}
struct Books: Shelf {
    var items: [String]
    static func empty() -> Books { Books(items: []) }
    static var label: String { "books" }
    init(items: [String]) { self.items = items }
    func first() -> String? { items.first }
}
struct Cups: Shelf {
    var items: [Int]
    static func empty() -> Cups { Cups(items: [0]) }
    static var label: String { "cups" }
    init(items: [Int]) { self.items = items + items }
    func first() -> Int? { items.first }
}
func info<S: Shelf>(_ s: S) -> String {
    let e: S = S.empty()
    let c: S = S(items: s.items)
    return "\(S.label) \(e.items.count) \(c.items.count)"
}
let shelves: [any Shelf] = [Books(items: ["a"]), Cups(items: [1, 2])]
for s in shelves { print(info(s), s.first() ?? "none") }
