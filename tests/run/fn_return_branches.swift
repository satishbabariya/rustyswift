// #218: a function returning a function type may return different closures from different
// branches (each returned value is boxed to one type).
enum Op {
    case inc, dbl, neg
}
func scaler(_ k: Int, negate: Bool) -> (Int) -> Int {
    if negate {
        return { x in -x * k }
    }
    return { x in x * k }
}
func counter(start: Int, step: Int) -> () -> Int {
    var n = start
    if step == 0 {
        return { n }
    }
    return {
        n += step
        return n
    }
}
func op(_ o: Op) -> (Int) -> Int {
    switch o {
    case .inc: return { $0 + 1 }
    case .dbl: return { $0 * 2 }
    case .neg: return { -$0 }
    }
}
enum ParseError: Error {
    case unknown(String)
}
func parsed(_ s: String) throws -> (Int, Int) -> Int {
    if s == "+" {
        return { $0 + $1 }
    }
    if s == "*" {
        return { $0 * $1 }
    }
    throw ParseError.unknown(s)
}
func pick<T>(_ first: Bool, _ a: T, _ b: T) -> () -> T {
    if first {
        return { copy a }
    }
    return { copy b }
}
struct Machine {
    var bias: Int
    func adjuster(up: Bool) -> (Int) -> Int {
        let b = bias
        if up {
            return { $0 + b }
        }
        return { $0 - b }
    }
}
print(scaler(3, negate: true)(2), scaler(3, negate: false)(2))
let c = counter(start: 10, step: 5)
print(c(), c(), counter(start: 4, step: 0)())
print([Op.inc, .dbl, .neg].map { op($0)(7) })
do {
    let f = try parsed("*")
    print(f(6, 7), try parsed("+")(1, 2))
    _ = try parsed("?")
} catch ParseError.unknown(let s) {
    print("unknown \(s)")
} catch {
    print("other")
}
print(pick(true, "a", "b")(), pick(false, 1, 2)())
let m = Machine(bias: 10)
print(m.adjuster(up: true)(1), m.adjuster(up: false)(1))
var fs: [(Int) -> Int] = []
for o in [Op.dbl, .inc] {
    fs.append(op(o))
}
print(fs.map { $0(5) })
struct Holder<T> {
    var a: T
    var b: T
    func getter(_ first: Bool) -> () -> T {
        let x = copy a
        let y = copy b
        if first {
            return { copy x }
        }
        return { copy y }
    }
}
let h = Holder(a: "left", b: "right")
print(h.getter(true)(), h.getter(false)())
