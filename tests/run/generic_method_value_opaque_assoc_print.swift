protocol Renderer { associatedtype Output; func render(_ s: String) -> Output }
struct Upper: Renderer { func render(_ s: String) -> String { s.uppercased() } }
struct Length: Renderer { func render(_ s: String) -> Int { s.count } }
struct Chain<A: Renderer, B: Renderer>: Renderer where A.Output == String {
    let a: A, b: B
    func render(_ s: String) -> B.Output { b.render(a.render(s)) }
}
func make() -> some Renderer { Chain(a: Upper(), b: Length()) }
func apply<R: Renderer>(_ r: R, to xs: [String]) -> [R.Output] { xs.map(r.render) }
print(apply(Upper(), to: ["ab", "c"]), apply(Chain(a: Upper(), b: Length()), to: ["abc"]))
print(make().render("hello"))
extension Array where Element: Numeric {
    func sum() -> Element { reduce(0, +) }
}
extension Sequence where Element: Hashable {
    func uniqued() -> [Element] { var s = Set<Element>(); return filter { s.insert($0).inserted } }
}
extension Collection {
    subscript(safe i: Index) -> Element? { indices.contains(i) ? self[i] : nil }
}
print([1, 2, 3].sum(), [1.5, 2].sum(), [3, 1, 3, 2, 1].uniqued(), [1, 2][safe: 5] as Any, ["a"][safe: 0] ?? "")
struct Temperature: Comparable, Hashable, ExpressibleByFloatLiteral {
    var c: Double
    init(floatLiteral v: Double) { c = v }
    static func < (a: Temperature, b: Temperature) -> Bool { a.c < b.c }
}
let temps: [Temperature] = [21.5, 18.0, 25.25]
print(temps.max()!.c, temps.sorted().map(\.c), Set(temps).count)
