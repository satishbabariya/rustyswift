func makeCounter(start: Int = 0, step: Int = 1) -> (inc: () -> Int, reset: () -> Void) {
    var n = start
    return ({ n += step; return n }, { n = start })
}
let c = makeCounter(step: 2)
print(c.inc(), c.inc(), { c.reset(); return c.inc() }())
var x = 10
let byValue = { [x] in x * 2 }, byRef = { x * 2 }
x = 20
print(byValue(), byRef())
var actions: [() -> String] = []
for i in 1...3 { actions.append { "a\(i)" } }
print(actions.map { $0() })
func logIf(_ cond: Bool, _ msg: @autoclosure () -> String) -> String { cond ? msg() : "-" }
var evaluated = 0
func expensive() -> String { evaluated += 1; return "computed" }
print(logIf(false, expensive()), logIf(true, expensive()), evaluated)
func order() -> [Int] { var out: [Int] = []; do { defer { out.append(1) }; defer { out.append(2) }; out.append(0) }; out.append(3); return out }
print(order())
var fact: (Int) -> Int = { $0 }
fact = { n in n <= 1 ? 1 : n * fact(n - 1) }
print(fact(10))
let compose: (@escaping (Int) -> Int, @escaping (Int) -> Int) -> (Int) -> Int = { f, g in { g(f($0)) } }
let inc = { $0 + 1 }, dbl = { $0 * 2 }
print(compose(inc, dbl)(5), [inc, dbl, compose(dbl, inc)].map { $0(3) })
func local() -> [Int] {
    var total = 0
    let report = { total * 10 }
    var out: [Int] = []
    for i in 1...3 { total += i; out.append(report()) }
    return out
}
print(local())
