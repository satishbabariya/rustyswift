// class-constrained protocols with associated types: 'any Node' is a shared reference
protocol Node: AnyObject {
    associatedtype Payload
    var payload: Payload { get }
    var name: String { get set }
    func describe() -> String
}
final class Leaf: Node {
    var payload: Int
    var name = "leaf"
    init(_ p: Int) { payload = p }
    func describe() -> String { "\(name):\(payload)" }
}
final class Box2: Node {
    var payload: [String] = ["a"]
    var name = "box"
    func describe() -> String { "\(name)\(payload)" }
}
func rename<N: Node>(_ n: N, _ s: String) { n.name = s }
let l = Leaf(3)
let ns: [any Node] = [l, Box2()]
for n in ns { print(n.describe(), n.payload) }
ns[0].name = "changed"
print(l.name, ns[0] === l)
rename(ns[1], "opened")
print(ns[1].describe())
if let x = ns[0] as? Leaf { print("leaf", x.payload) }
protocol Owner: AnyObject {
    associatedtype Pet: Hashable
    var pets: [Pet] { get set }
    func favorite() -> Pet?
}
protocol Keeper: Owner { var title: String { get } }
final class Alice: Keeper {
    var pets = ["cat", "dog"]
    var title: String { "Ms" }
    func favorite() -> String? { pets.first }
}
final class Bob: Owner {
    var pets = [3, 4]
    func favorite() -> Int? { pets.last }
}
func adopt<O: Owner>(_ o: O, _ p: O.Pet) { o.pets.append(p) }
let a = Alice()
let owners: [any Owner] = [a, Bob()]
for o in owners { print(o.pets, o.favorite() ?? "none", o.pets.count) }
adopt(owners[0] as! Alice, "fish")
print(a.pets.count, owners[0].pets.count)
let k: any Keeper = a
print(k.title, k.pets.count, k === a)
let x: Any = Bob()
if let o = x as? any Owner { print("owner", o.pets) }
print(x is any Keeper, owners[1] is Bob)
print(owners[1])
let up: any Owner = k
print(up.pets.count, up === a)
func name<O: Owner>(_ o: O) -> String { "\(o.pets.count)" }
print(name(up), name(k))
