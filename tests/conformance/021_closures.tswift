// Closures: shorthand arguments, trailing closures, captures, escaping closures.
let add: (Int, Int) -> Int = { a, b in a + b }
print(add(2, 3))
let names = ["Charlie", "alice", "Bob", "dave"]
print(names.sorted())
print(names.sorted { $0.lowercased() < $1.lowercased() })
print(names.sorted { $0.count < $1.count })

var counter = 0
var increment = { counter += 1 }
increment()
increment()
print(counter)

func makeMultiplier(_ factor: Int) -> (Int) -> Int {
    return { $0 * factor }
}
let triple = makeMultiplier(3)
print(triple(7))

func makeAccumulator() -> (Int) -> Int {
    var sum = 0
    return { x in
        sum += x
        return sum
    }
}
var acc = makeAccumulator()
print(acc(5), acc(10), acc(-3))

let transforms: [(Int) -> Int] = [{ $0 + 1 }, { $0 * 2 }, { $0 * $0 }]
var v = 3
for t in transforms {
    v = t(v)
}
print(v)

func compose(_ f: @escaping (Int) -> Int, _ g: @escaping (Int) -> Int) -> (Int) -> Int {
    { g(f($0)) }
}
let incThenDouble = compose({ $0 + 1 }, { $0 * 2 })
print(incThenDouble(5))
let total = [1, 2, 3, 4].reduce(into: 0) { $0 += $1 }
print(total)
