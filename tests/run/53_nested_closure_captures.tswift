// #163: closures that return closures capture copies; stored closures are shared references
func curry<A, B, C>(_ f: @escaping (A, B) -> C) -> (A) -> (B) -> C {
    return { a in { b in f(a, b) } }
}
func flip<A, B, C>(_ f: @escaping (A) -> (B) -> C) -> (B) -> (A) -> C {
    return { b in { a in f(a)(b) } }
}
func compose<A, B, C>(_ f: @escaping (A) -> B, _ g: @escaping (B) -> C) -> (A) -> C {
    return { g(f($0)) }
}
func join(_ a: String, _ b: String) -> String { a + "-" + b }
func sub(_ a: Int, _ b: Int) -> Int { a - b }

// a captured String is copied each time the inner closure runs
let greet = curry(join)("hi")
print(greet("ann"), greet("bob"))
let both = curry(join)
let x = both("x")
let y = both("y")
print(x("1"), y("2"), x("3"))

// argument order swapped, calling the curried function twice
let minus = flip(curry(sub))
let minusTen = minus(10)
print(minusTen(15), minusTen(100), minus(1)(1))

// a stored closure is shared: put it in an array and pass it on
let negate = curry(sub)(0)
let pipeline: [(Int) -> Int] = [negate, negate, compose(negate, { $0 * 10 })]
print(pipeline.map { $0(2) })
let chained = pipeline.reduce({ (n: Int) in n }) { acc, f in compose(acc, f) }
print(chained(1), chained(2), negate(7))
