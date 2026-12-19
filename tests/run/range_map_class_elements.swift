// `(0..<n).map { City($0) }` is an Array of the class: members of its elements are class members
protocol Node: AnyObject { var id: Int { get }; var neighbors: [Node] { get set } }
final class City: Node {
    let id: Int; var neighbors: [Node] = []
    init(_ id: Int) { self.id = id }
}
let a = City(1), b = City(2)
a.neighbors.append(b)
print(a.neighbors.map { $0.id })
let cs = (0..<3).map { City($0) }
cs[0].neighbors.append(cs[1])
print(cs[0].neighbors.map { $0.id }, cs[0].neighbors.map { ($0 as! City).id })
