// Function composition and currying with generic higher-order functions, partial application,
// functions as values, and a point-free style pipeline.
func compose<A, B, C>(_ f: @escaping (A) -> B, _ g: @escaping (B) -> C) -> (A) -> C {
    return { g(f($0)) }
}

func curry<A, B, C>(_ f: @escaping (A, B) -> C) -> (A) -> (B) -> C {
    return { a in { b in f(a, b) } }
}

func flip<A, B, C>(_ f: @escaping (A) -> (B) -> C) -> (B) -> (A) -> C {
    return { b in { a in f(a)(b) } }
}

func iterate<T>(_ n: Int, _ f: @escaping (T) -> T) -> (T) -> T {
    return { x in
        var v = x
        for _ in 0..<n {
            v = f(v)
        }
        return v
    }
}

func add(_ a: Int, _ b: Int) -> Int { a + b }
func power(_ base: Int, _ exp: Int) -> Int {
    var r = 1
    for _ in 0..<exp {
        r *= base
    }
    return r
}

let inc = curry(add)(1)
let double = { (x: Int) -> Int in x * 2 }
let incThenDouble = compose(inc, double)
let doubleThenInc = compose(double, inc)
print(incThenDouble(5), doubleThenInc(5))
let toText = compose(incThenDouble, { (n: Int) -> String in "<\(n)>" })
print([1, 2, 3].map(toText))
let pow2 = flip(curry(power))(2)
let pow3 = flip(curry(power))(3)
print(pow2(5), pow3(2), curry(power)(2)(10))
let addFive = iterate(5, inc)
print(addFive(0), iterate(3, double)(1), iterate(2, { (s: String) in s + s })("ab"))
let shout = compose({ (s: String) in s.uppercased() }, { $0 + "!" })
print(shout("hey"))
let steps: [(Int) -> Int] = [inc, double, iterate(2, inc)]
let all = steps.reduce({ (x: Int) in x }) { acc, f in compose(acc, f) }
print(all(1), all(10))
