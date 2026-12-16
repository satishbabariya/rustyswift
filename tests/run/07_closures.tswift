let numbers = [1, 2, 3, 4, 5, 6]
let doubled = numbers.map { $0 * 2 }
let evens = numbers.filter { $0 % 2 == 0 }
let total = numbers.reduce(0) { acc, x in acc + x }
print(doubled)
print(evens)
print(total)

func apply(_ f: (Int) -> Int, to x: Int) -> Int {
    f(x)
}
let offset = 100
print(apply({ x in x + offset }, to: 5))

var log: [String] = []
for (i, n) in numbers.enumerated() where n > 4 {
    log.append("\(i):\(n)")
}
print(log)
