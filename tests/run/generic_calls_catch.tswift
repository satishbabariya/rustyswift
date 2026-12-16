// #117: a generic method's result type is inferred (class properties read through it)
final class Ref<T> {
    var value: T
    init(_ value: T) { self.value = value }
    func map<U>(_ f: (T) -> U) -> Ref<U> { Ref<U>(f(value)) }
    func pair<U>(_ other: U) -> Ref<(T, U)> { Ref<(T, U)>((value, other)) }
}
struct Box<T> {
    var item: T
    func map<U>(_ f: (T) -> U) -> Box<U> { Box<U>(item: f(copy item)) }
}
let r = Ref(3)
let doubled = r.map { $0 * 2 }
print(doubled.value + 1)
let s = r.map { "v\($0)" }
print(s.value + "!")
let p = r.pair("x")
print(p.value.0 + 1, p.value.1 + "y")
print(Box(item: 4).map { $0 * 10 }.item + 1)

// #126: `contains` and `firstIndex(of:)` only borrow a generic argument
func has<T: Hashable>(_ s: Set<T>, _ x: T) -> Bool {
    s.contains(x) && s.contains(x)
}
func position<T: Equatable>(_ xs: [T], _ x: T) -> Int {
    if xs.contains(x), let i = xs.firstIndex(of: x) { return i }
    return -1
}
print(has([1, 2], 2), has(["a"], "b"), position(["a", "b"], "b"))

// #127: case patterns mixed with `as`/`is` clauses
enum ParseError: Error { case empty, bad(String) }
enum IOError: Error { case closed, busy(Int) }
struct Oops: Error { let code: Int }
func run(_ s: String) throws {
    switch s {
    case "": throw ParseError.empty
    case "io": throw IOError.closed
    case "busy": throw IOError.busy(3)
    case "oops": throw Oops(code: 7)
    default: throw ParseError.bad(s)
    }
}
func classify(_ s: String) throws -> String {
    do {
        try run(s)
        return "ok"
    } catch ParseError.empty {
        return "empty"
    } catch let e as Oops where e.code > 5 {
        return "big oops \(e.code)"
    } catch IOError.busy(let n) {
        return "busy \(n)"
    } catch is IOError {
        return "some io"
    }
}
for s in ["", "x", "io", "busy", "oops"] {
    do {
        print(try classify(s))
    } catch let e as ParseError {
        print("parse error", e)
    } catch {
        print("other", error)
    }
}
