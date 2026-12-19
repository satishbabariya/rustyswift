// `as!`, `as?` and `is` with an Array target cast each element; `as?` is nil unless all cast
protocol Node: AnyObject { var id: Int { get } }
final class City: Node { let id: Int; init(_ id: Int) { self.id = id } }
final class Town: Node { let id: Int; init(_ id: Int) { self.id = id } }
let ns: [Node] = [City(1), City(2)]
let mixed: [Node] = [City(3), Town(4)]
print((ns as! [City]).map(\.id), (ns as? [City])?.count ?? -1, (mixed as? [City])?.count ?? -1)
print(ns is [City], mixed is [City])
class Animal { func s() -> String { "a" } }
class Dog: Animal { override func s() -> String { "d" } }
let zs: [Animal] = [Dog(), Dog()]
if let ds = zs as? [Dog] { print(ds.count, ds[0].s()) }
