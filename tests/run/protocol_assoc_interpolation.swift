// A protocol extension interpolating values of the protocol's associated type (`"\(id)"` with
// `associatedtype ID: Hashable`): each conforming type's own description, as in Swift.
protocol Identified {
    associatedtype ID: Hashable
    var id: ID { get }
    var parent: ID? { get }
}
protocol Entity: Identified { var name: String { get } }
extension Entity {
    var label: String { "\(name)#\(id)" }
    var parentLabel: String { "parent=\(parent.map { "\($0)" } ?? "none")" }
    func line(_ others: [ID]) -> String { "\(id) -> \(others)" }
    func show() { print("show", id, self.id) }
}
struct Key: Hashable { var a: Int; var b: String }
struct Code: Hashable, CustomStringConvertible { var n: Int; var description: String { "C\(n)" } }
struct U: Entity { let id: Int; let parent: Int?; let name: String }
struct V: Entity { let id: Key; let parent: Key?; let name: String }
struct W: Entity { let id: Code; let parent: Code?; let name: String }
let u = U(id: 3, parent: nil, name: "u")
let v = V(id: Key(a: 1, b: "k"), parent: Key(a: 0, b: "r"), name: "v")
let w = W(id: Code(n: 7), parent: nil, name: "w")
print(u.label, v.label, w.label)
print(u.parentLabel); print(v.parentLabel); print(w.parentLabel)
print(u.line([4, 5]), w.line([Code(n: 1)]))
u.show(); v.show(); w.show()
