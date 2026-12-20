// A recursive nested function shares a variable with escaping closures: it is lifted, and takes
// the variable's box as a parameter, so its changes and theirs are to one variable.

final class Hub {
    var handlers: [() -> Void] = []
    func on(_ f: @escaping () -> Void) { handlers.append(f) }
    func fire() { for h in handlers { h() } }
}

// a recursive nested function and an escaping closure change one variable
func walk(_ hub: Hub) {
    var visited = 0
    func visit(_ n: Int) {
        visited += 1
        if n > 0 { visit(n - 1) }
    }
    hub.on { visit(2) }
    hub.on { visited *= 10 }
    visit(1)
    hub.fire()
    print("visited", visited)
    visit(0)
    print("again", visited)
}

// a memoized recursive function returned, whose cache the caller also reads through a closure
func memoFib() -> (fib: (Int) -> Int, size: () -> Int) {
    var memo: [Int: Int] = [:]
    func fib(_ n: Int) -> Int {
        if n < 2 { return n }
        if let v = memo[n] { return v }
        let v = fib(n - 1) + fib(n - 2)
        memo[n] = v
        return v
    }
    return (fib, { memo.count })
}

// the counter-generator shape with a recursive helper
func makeCounter(step: Int) -> () -> Int {
    var total = 0
    func bump(_ times: Int) -> Int {
        if times == 0 { return total }
        total += step
        return bump(times - 1)
    }
    return { bump(1) }
}

// a recursive function given `inout` access to a shared variable, and one that reads it
func depth(_ hub: Hub) {
    var log: [String] = []
    func note(_ s: String, _ k: Int) {
        if k == 0 { return }
        log.append("\(s)\(k)")
        note(s, k - 1)
    }
    func add(_ xs: inout [String]) { xs.append("x") }
    hub.on { note("h", 2); add(&log) }
    note("m", 1)
    hub.fire()
    print(log)
}

let hub = Hub()
walk(hub)
let (f, size) = memoFib()
print(f(30), size(), f(10), size())
let a = makeCounter(step: 5), b = makeCounter(step: 2)
print(a(), a(), b(), a())
depth(Hub())
