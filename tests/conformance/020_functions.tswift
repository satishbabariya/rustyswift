// Functions: argument labels, defaults, tuples, inout, overloading by label, nesting.
func greet(_ name: String, greeting: String = "Hello", punctuation: String = "!") -> String {
    "\(greeting), \(name)\(punctuation)"
}
print(greet("Ann"))
print(greet("Bob", greeting: "Hi"))
print(greet("Cy", punctuation: "?"))
print(greet("Di", greeting: "Yo", punctuation: "."))

func move(from start: Int, to end: Int) -> Int {
    end - start
}
print(move(from: 3, to: 10))

func minMax(_ xs: [Int]) -> (min: Int, max: Int) {
    var lo = xs[0], hi = xs[0]
    for x in xs {
        if x < lo { lo = x }
        if x > hi { hi = x }
    }
    return (lo, hi)
}
let r = minMax([4, -2, 9, 1])
print(r.min, r.max)
print(r)

func swapValues(_ a: inout Int, _ b: inout Int) {
    let t = a
    a = b
    b = t
}
var p = 1, q = 2
swapValues(&p, &q)
print(p, q)

func increment(_ x: inout Int, by step: Int = 1) {
    x += step
}
var c = 0
increment(&c)
increment(&c, by: 10)
print(c)

func area(width: Int, height: Int) -> Int { width * height }
func area(side: Int) -> Int { side * side }
print(area(width: 3, height: 4), area(side: 5))

func outer() -> Int {
    func inner(_ x: Int) -> Int { x * 2 }
    return inner(21)
}
print(outer())

func sumOf(_ f: (Int) -> Int, upTo n: Int) -> Int {
    var s = 0
    for i in 1...n {
        s += f(i)
    }
    return s
}
func square(_ x: Int) -> Int { x * x }
print(sumOf(square, upTo: 4))
let op: (Int, Int) -> Int = { $0 * 10 + $1 }
print(op(4, 2))
