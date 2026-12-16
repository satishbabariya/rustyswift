// Recursion and memoization: a memoized Fibonacci with a dictionary cache in a class that
// counts calls, a naive version counting calls through inout, and an enum with an init.
final class Memo {
    var cache: [Int: Int] = [:]
    var calls = 0
    func fib(_ n: Int) -> Int {
        calls += 1
        if n < 2 {
            return n
        }
        if let v = cache[n] {
            return v
        }
        let v = fib(n - 1) + fib(n - 2)
        cache[n] = v
        return v
    }
}

enum Parity {
    case even, odd
    init(_ n: Int) {
        self = n % 2 == 0 ? .even : .odd
    }
    var symbol: String {
        switch self {
        case .even: return "E"
        case .odd: return "O"
        }
    }
}

func naiveFib(_ n: Int, _ calls: inout Int) -> Int {
    calls += 1
    return n < 2 ? n : naiveFib(n - 1, &calls) + naiveFib(n - 2, &calls)
}

let m = Memo()
print(m.fib(30), m.calls)
var c = 0
print(naiveFib(15, &c), c)
print((0..<10).map { Parity(m.fib($0)).symbol }.joined())
print(m.fib(50), m.cache.count)
