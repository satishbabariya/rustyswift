// generic requirements called on 'any P' (with 'Any' for their type parameters)
protocol Bin {
    associatedtype Item
    var size: Int { get }
    func put<T>(_ x: T) -> Int
    func show<T>(_ xs: [T], label: String) -> String
    func keep<T: CustomStringConvertible>(_ x: T) -> String
}
struct B: Bin {
    typealias Item = Int
    var size: Int { 0 }
    func put<T>(_ x: T) -> Int { [x].count }
    func show<T>(_ xs: [T], label: String) -> String { "\(label): \(xs.count)" }
    func keep<T: CustomStringConvertible>(_ x: T) -> String { x.description }
}
let b: any Bin = B()
print(b.put(3), b.put("s"))
print(b.show([1, 2], label: "l"))
print(b.keep(5))
func opened<X: Bin>(_ b: X) -> Int { b.put(true) + b.size }
print(opened(b))
protocol Named { func greet<T: CustomStringConvertible>(_ x: T?) -> String }
struct N: Named { func greet<T: CustomStringConvertible>(_ x: T?) -> String { "hi \(x?.description ?? "-")" } }
let nm: any Named = N()
print(nm.greet(4), nm.greet(Optional<Int>.none))
