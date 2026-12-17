// error: a `switch` with `as` or `is` patterns needs a named value; bind it with `let` first
// error: `as` and `is` patterns cannot be mixed with other patterns in one `switch`
// not-error: E0
class Node {}
final class Leaf: Node {}
func make() -> Node { Leaf() }
switch make() {
case is Leaf: print("leaf")
default: print("node")
}
let n: Node = Leaf()
let k = 1
switch n {
case is Leaf: print("leaf")
default: print("node")
}
switch k {
case 1: print("one")
case is Int: print("int")
default: break
}
