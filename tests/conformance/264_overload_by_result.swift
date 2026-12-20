// Overloads that differ only by result type, chosen by the call's context: initializer and
// method arguments, collection literals, closures, ternaries, returns and optionals.
func value() -> Int { 42 }
func value() -> String { "forty-two" }
struct W { var s: String; var n: Int }
struct T {
    func take(_ s: String) -> String { "took \(s)" }
    func take(n: Int) -> Int { n + 1 }
}
class K {
    var name: String
    init(name: String) { self.name = name }
    func rename(_ to: String) { name = to }
}
let w = W(s: value(), n: value())
print(w.s, w.n)
let t = T()
print(t.take(value()), t.take(n: value()))
let k = K(name: value())
k.rename(value())
print(k.name)
let xs: [Int] = [value(), 1]
let ys: [String] = [value(), "x"]
print(xs, ys)
let f: () -> Int = { value() }
print(f())
let cond = true
let z: Int = cond ? value() : 0
print(z)
let dict: [String: Int] = ["a": value()]
print(dict)
func ret() -> String {
    if cond { return value() }
    return "no"
}
print(ret())
let opt: String? = cond ? value() : nil
print(opt ?? "")
