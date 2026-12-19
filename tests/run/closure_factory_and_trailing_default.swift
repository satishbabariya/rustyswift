// a closure that builds closures: each one changes its own copy of `n`
let makeCounter = { (start: Int) -> () -> Int in
    var n = start
    return { n += 1; return n }
}
let c1 = makeCounter(0)
let c2 = makeCounter(10)
print(c1(), c1(), c2(), c1(), c2())
let counter = { () -> () -> Int in var n = 0; return { n += 1; return n } }()
print(counter(), counter(), counter())
// a read-only capture from the enclosing closure is still copied
let adder = { (a: Int) -> (Int) -> Int in { b in a + b } }
print(adder(2)(3), adder(5)(5))
// a trailing closure skips a defaulted parameter that can't hold a function
class Node {
    var value: String
    var children: [Node] = []
    init(_ v: String) { value = v }
    func walk(_ depth: Int = 0, _ f: (String, Int) -> Void) {
        f(value, depth)
        for c in children { c.walk(depth + 1, f) }
    }
}
func repeatIt(_ times: Int = 2, label: String = "x", _ body: (Int) -> Void) {
    for i in 0..<times { body(i) }
}
let root = Node("root")
root.children = [Node("a"), Node("b")]
root.children[0].children = [Node("a1")]
root.walk { v, d in print(String(repeating: "  ", count: d) + v) }
root.walk(1) { v, d in print(d, v) }
repeatIt { print("i", $0) }
repeatIt(3) { print("j", $0) }
