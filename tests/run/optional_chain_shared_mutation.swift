// A change through an optional chain (`p?.x = v`, `xs?.append(v)`) to a class's stored
// property, or to a variable an escaping closure shares, changes the property or the variable
// itself, not a copy.

final class C { var opt: [Int]? = [1]; var p: P? = P() }
struct P { var x = 0; var d: [String: Int] = [:] }
func classProperties() {
    let c = C()
    c.opt?.append(3)
    c.p?.x = 4
    c.p?.d["a"] = 1
    c.p?.x += 1
    if c.opt?.isEmpty == false { print("ne") }
    let n = c.opt?.count
    print(c.opt!, c.p!.x, c.p!.d, n ?? 0)
}
classProperties()

final class Node { var v = 0 }
struct Model {
    var onChange: (() -> Void)? = nil
}
func edge() {
    var obj = Node()
    var opt: [Int]? = [1]
    var state = "idle"
    var m = Model()
    m.onChange = { obj = Node(); obj.v += 5; opt?.append(2); state = "busy" }
    m.onChange?()
    if let o = opt { print(o.count) }
    switch state { case "busy": print("busy"); default: print("other") }
    for x in opt ?? [] { print(x, terminator: " ") }
    print(obj.v, state.count, "\(state)!")
    let alias = obj
    alias.v += 1
    print(obj.v)
    var counter = 0
    let inc = { counter += 1 }
    inc(); inc()
    m.onChange = { counter += 100 }
    m.onChange?()
    print(counter)
}
edge()
