func apply(_ x: Int, _ y: inout Int, _ f: (Int, inout Int) -> Void) { f(x, &y) }
var v = 0
apply(5, &v) { x, y in y = x * 2 }
print(v)
let g: (inout Int, inout Int) -> Void = { a, b in swap(&a, &b) }
var p = 1, q = 2
g(&p, &q)
print(p, q)
struct person { var name: String }
print([person(name: "a")].map(\person.name))
