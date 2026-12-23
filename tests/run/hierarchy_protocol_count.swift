// a computed property named like a renamed builtin (`count`) meets a protocol requirement in a
// class hierarchy
protocol Cache {
    var count: Int { get }
    func echo(_ x: Int) -> Int
}
class Node: Cache {
    var count: Int { 7 }
    func echo(_ x: Int) -> Int { x }
}
final class Leaf: Node {}
func run<C: Cache>(_ c: C) { print(c.count, c.echo(1)) }
run(Node()); run(Leaf())
