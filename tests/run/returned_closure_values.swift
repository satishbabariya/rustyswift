// A closure a call returns, held in an unannotated `let`, is a Swift closure value: it can be
// passed on and used again. A generic function's result type is inferred through closure
// arguments (their annotations and bodies).
func compose<A, B, C>(_ f: @escaping (A) -> B, _ g: @escaping (B) -> C) -> (A) -> C {
    { g(f($0)) }
}
func twice(_ f: (Int) -> Int, _ x: Int) -> Int { f(f(x)) }
func memoize<K: Hashable, V>(_ f: @escaping (K) -> V) -> (K) -> V {
    var cache: [K: V] = [:]
    return { k in
        if let v = cache[k] { return v }
        let v = f(k)
        cache[k] = v
        return v
    }
}

let inc: (Int) -> Int = { $0 + 1 }
let inc2 = compose(inc, inc)
let inc4 = compose(inc2, inc2)
print(inc2(0), inc4(0), twice(inc4, 0), twice(inc2, 1))
var fs: [(Int) -> Int] = [inc, inc2]
fs.append(inc4)
print(fs.map { $0(0) })

let shout = compose({ (s: String) in s.uppercased() }, { $0 + "!" })
let len = compose(shout, { $0.count })
print(shout("hi"), len("hello"), len("hey") + 1)

var calls = 0
let square = memoize { (n: Int) -> Int in calls += 1; return n * n }
let again = square
print(square(4), again(4), square(5), calls)
