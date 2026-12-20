// A recursive nested function that changes what it captures, returned as a closure value
// (from a closure called at once, and from a function).
let memo: (Int) -> Int = {
    var cache: [Int: Int] = [:]
    func fib(_ n: Int) -> Int {
        if n < 2 { return n }
        if let c = cache[n] { return c }
        let v = fib(n - 1) + fib(n - 2)
        cache[n] = v
        return v
    }
    return fib
}()
print(memo(50), memo(10))

func makeCounter(step: Int) -> () -> Int {
    var total = 0
    func bump(_ times: Int) -> Int {
        if times == 0 { return total }
        total += step
        return bump(times - 1)
    }
    return { bump(1) }
}
let next = makeCounter(step: 5)
print(next(), next(), next())

let walker: (Int) -> [Int] = {
    var seen: [Int] = []
    func collatz(_ n: Int) -> [Int] {
        seen.append(n)
        if n == 1 { return seen }
        return collatz(n % 2 == 0 ? n / 2 : 3 * n + 1)
    }
    return { n in seen = []; return collatz(n) }
}()
print(walker(6))
print(walker(3).count)
