// `as? any P`, `as? any P<Int>`, `is` for protocols with associated types
protocol Container<Item> {
    associatedtype Item
    var count: Int { get }
    func first() -> Item?
}
struct Ints: Container {
    var xs: [Int]
    var count: Int { xs.count }
    func first() -> Int? { xs.first }
}
struct Strs: Container {
    var xs: [String]
    var count: Int { xs.count }
    func first() -> String? { xs.first }
}
let things: [Any] = [Ints(xs: [4, 5]), Strs(xs: ["q"]), 7]
for t in things {
    if let c = t as? any Container<Int> {
        let f: Int? = c.first()
        print("ints", c.count, f ?? -1)
    } else if let c = t as? any Container<String> {
        print("strs", c.first() ?? "")
    } else {
        print("neither", t is any Container<Int>)
    }
}
let e: any Container = Ints(xs: [1, 2, 3])
if let ints = e as? any Container<Int> { print(ints.count + (ints.first() ?? 0)) }
print(e is any Container<String>)
let arr: [any Container] = [Ints(xs: [1]), Strs(xs: ["x", "y"])]
print(arr.map { $0.count })
let forced = e as! any Container<Int>
print(forced.first()!)
let anyv: Any = e
print(anyv is Ints, (anyv as? any Container)?.count ?? 0)
let opt: (any Container)? = e
print((opt as? any Container<Int>)?.count ?? 0)
let typed: any Container<Int> = Ints(xs: [5])
print(typed is Ints, (typed as? Ints)?.xs ?? [], typed is any Container<String>)
