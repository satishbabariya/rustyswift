func makeCounter() -> () -> Int {
    var n = 0
    func next() -> Int { n += 1; return n }
    return next
}
let c = makeCounter()
print(c(), c(), c())
func adder(_ k: Int) -> (Int) -> Int {
    func add(_ x: Int) -> Int { x + k }
    return add
}
print(adder(3)(4))
func memoFib() -> (Int) -> Int {
    var memo: [Int: Int] = [:]
    func fib(_ n: Int) -> Int {
        if n < 2 { return n }
        if let v = memo[n] { return v }
        let v = fib(n - 1) + fib(n - 2); memo[n] = v; return v
    }
    return fib
}
let f = memoFib()
print(f(50))
func countdowns(_ xs: [Int]) -> [Int] {
    var calls = 0
    func steps(_ n: Int) -> Int { calls += 1; return n <= 0 ? 0 : 1 + steps(n - 2) }
    let r = xs.map(steps)
    print("calls", calls)
    return r
}
print(countdowns([4, 5, 0]))
