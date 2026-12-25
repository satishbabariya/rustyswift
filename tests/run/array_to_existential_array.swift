protocol D { var s: String { get } }
struct X: D { var s: String { "x" } }
final class Y: D { var s: String { "y" } }
class Z: D { var s: String { "z" } }
class Z2: Z {}
let xs = [X(), X()]
let a: [any D] = xs
let ys = [Y()]
let b: [any D] = ys
print(a.map(\.s), b.map(\.s))
let zs: [Z] = [Z(), Z2()]
let c: [any D] = zs
print(c.map(\.s))
func names(_ ds: [any D]) -> String { ds.map(\.s).joined() }
print(names(xs), names(zs))
var all: [any D] = []
all = xs
print(all.count, xs.count)
