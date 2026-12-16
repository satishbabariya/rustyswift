// Closure parameters are FnMut, `let` closures may mutate captures (#40); stored closures
// passed to function parameters (#66).
func runTwice(_ f: () -> Void) {
    f()
    f()
}
var hits = 0
runTwice { hits += 1 }
print(hits)

func makeAdder(_ n: Int) -> (Int) -> Int {
    return { $0 + n }
}
let add2 = makeAdder(2)
print(add2(1), add2(40))

func makeCounter() -> () -> Int {
    var c = 0
    return {
        c += 1
        return c
    }
}
let counter = makeCounter()
print(counter(), counter())

var total = 0
let addTo = { (n: Int) in total += n }
addTo(5)
addTo(7)
print(total)

func twice(_ f: (Int) -> Int, _ x: Int) -> Int { f(f(x)) }
func apply(_ f: (Int) -> Int, _ x: Int) -> Int { f(x) }
let square: (Int) -> Int = { $0 * $0 }
print(twice(square, 3), apply(square, 4))
struct Op { var name: String; var run: (Int) -> Int }
let op = Op(name: "inc", run: { $0 + 1 })
print(apply(op.run, 1))
let ops: [(Int) -> Int] = [{ $0 - 1 }, copy square]
print(apply(ops[0], 10), [1, 2, 3].map(square))

func sumWith(_ xs: [Int], _ f: (Int) -> Int) -> Int {
    var s = 0
    for x in xs { s += f(x) }
    return s
}
print(sumWith([1, 2, 3], square))
