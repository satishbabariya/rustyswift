protocol Formatter { associatedtype Output; func render(_ s: String) -> Output }
struct Count: Formatter { func render(_ s: String) -> Int { s.count } }
func show<R: Formatter>(_ r: R) { print(r.render("abc")) }
func make() -> some Formatter { Count() }
show(Count())
print(make().render("hello"))
let v = make().render("hi")
print("v = \(v)")
