class Node {}
class Leaf: Node {}
func pick<T>(_ x: Any, _ t: T.Type) -> T? { x as? T }
func isT<T>(_ x: Any, _ t: T) -> Bool { x is T }
let n: Node = Leaf()
print(pick(Leaf(), Node.self) != nil, pick(n, Leaf.self) != nil, isT(Leaf(), Node()), isT(Node(), Leaf()), pick(Node(), Node.self) != nil)
