// error: a class ('Node') conforming to a protocol requirement that returns 'Self' ('renamed') is not supported in rustyswift yet
// What rustyswift does not support yet: Swift compiles it. A protocol extension's method
// returning `Self` works on a class; a requirement does not have a class's witness yet.
protocol Named {
    var name: String { get }
    func renamed(_ n: String) -> Self
}
class Node: Named {
    var name: String
    required init(name: String) { self.name = name }
    func renamed(_ n: String) -> Self { Self(name: n) }
}
print(Node(name: "a").renamed("b").name)
