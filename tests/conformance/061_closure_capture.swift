// Capture semantics: capture lists, per-iteration captures, independent counters.
var x = 10
let captureByValue = { [x] in x * 2 }
x = 50
print(captureByValue(), x)

var fns: [() -> Int] = []
for i in 1...3 {
    fns.append({ i * 100 })
}
print(fns.map { $0() })

func makeCounter() -> () -> Int {
    var count = 0
    return {
        count += 1
        return count
    }
}
var c1 = makeCounter()
var c2 = makeCounter()
print(c1(), c1(), c1(), c2())

var total = 0
var add = { (n: Int) in total += n }
add(5)
add(7)
print(total)

func runTwice(_ f: () -> Void) {
    f()
    f()
}
var hits = 0
runTwice { hits += 1 }
print(hits)
