// Overloads and optional enum case patterns combined with generics, closures, nested and local
// types, statics, protocol extensions and actors: the cases the #317 robustness sweep fixed.

// an implicit member prefers `Kind` to `Kind?`
struct Outer {
    enum Kind { case a, b }
    func g(_ k: Kind) -> String { "\(k)" }
    func g(_ k: Kind?) -> String { "opt" }
}
print(Outer().g(.a), Outer().g(nil))

// a literal promoted to an optional; a constructor call names its type
func f(_ x: Int?) -> String { "opt \(x ?? -1)" }
func f(_ x: String) -> String { "str \(x)" }
print(f(3), f("a"), f(nil))
func size(_ d: [String: Int]) -> Int { d.count }
func size(_ s: Set<Int>) -> Int { s.count * 10 }
func size(_ a: [Int]) -> Int { a.count * 100 }
print(size(["a": 1]), size(Set([1, 2])), size([1, 2, 3]))

// stored closures passed on from `$0`
func apply(_ f: (Int) -> Int, to x: Int) -> Int { f(x) }
func apply(_ f: (String) -> String, to x: String) -> String { f(x) }
let fs: [(Int) -> Int] = [{ $0 * 2 }, { $0 - 1 }]
print(fs.map { apply($0, to: 10) }, fs.map { g in apply(g, to: 1) })

// `async let` of an overload and of an actor method
func work<T>(_ x: T) async -> String { "generic" }
func work(_ x: Int) async -> String { "int" }
actor Counter {
    var n = 0
    func add(_ x: Int) -> Int { n += x; return n }
}
func both() async -> [String] {
    async let a = work(1)
    async let b = work("s")
    let c = Counter()
    async let d = c.add(5)
    return await [a, b, "\(d)"]
}
print(await both())

// overloads declared in a protocol extension, on a value and on a generic parameter
protocol Named { var name: String { get } }
extension Named {
    func tag(_ n: Int) -> String { "\(name)#\(n)" }
    func tag(_ s: String) -> String { "\(name)@\(s)" }
}
struct Dog: Named { var name = "rex" }
func tags<T: Named>(_ x: T) -> String { x.tag(1) + " " + x.tag("home") }
print(Dog().tag(2), tags(Dog()))

// a generic type's parameter in its members' overloads; `[T]` is more specialized than `T`
struct Stack<T> {
    var items: [T] = []
    static func of(_ x: T) -> Stack<T> { Stack(items: [x]) }
    static func of(_ xs: [T]) -> Stack<T> { Stack(items: xs) }
    mutating func push(_ x: T) { items.append(x) }
    mutating func push(_ xs: [T]) { items += xs }
}
var s = Stack<Int>.of(1)
s.push(2)
s.push([3, 4])
print(s.items, Stack<String>.of(["a", "b"]).items)

// a static and an instance method of one name and labels
struct Temp {
    var c: Double
    static func from(_ f: Double) -> Temp { Temp(c: (f - 32) / 1.8) }
    func from(_ d: Double) -> Temp { Temp(c: c + d) }
}
print(Temp.from(212.0).c, Temp(c: 1).from(2.0).c)

// `switch` over a local function's optional result
func classify(_ xs: [Int]) -> [String] {
    enum Kind { case small, big(Int) }
    func kind(_ x: Int) -> Kind? { x < 0 ? nil : (x < 10 ? .small : .big(x)) }
    return xs.map { x in
        switch kind(x) {
        case .small: return "small"
        case .big(let n): return "big \(n)"
        case nil: return "neg"
        }
    }
}
print(classify([1, 20, -3]))

// a property requirement witnessed by a stored property without a type annotation
protocol Labeled { var label: String { get } }
struct Pin: Labeled { var label = "pin" }
func show<L: Labeled>(_ x: L) -> String { x.label }
print(show(Pin()))
