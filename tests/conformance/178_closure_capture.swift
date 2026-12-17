// Closure capture: counters made by a factory each keep their own captured variable, a capture
// list copies a value at creation, a closure made after a change sees the new value, closures
// collected in a loop, and named strategies in an array of tuples.
func makeCounter(step: Int) -> () -> Int {
    var n = 0
    return {
        n += step
        return n
    }
}

let c1 = makeCounter(step: 1)
let c2 = makeCounter(step: 10)
print(c1(), c1(), c2(), c1(), c2())
var x = 5
let snapshot = { [x] in x * 2 }
x = 7
let later = { x * 2 }
print(snapshot(), later())
var actions: [() -> String] = []
for i in 1...3 {
    actions.append { "action \(i)" }
}
print(actions.map { $0() })
let ops: [(String, (Int, Int) -> Int)] = [("add", { $0 + $1 }), ("mul", { $0 * $1 }), ("max", { max($0, $1) })]
for (name, f) in ops {
    print(name, f(6, 7))
}
