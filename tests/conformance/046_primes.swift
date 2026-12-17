// Sieve of Eratosthenes, twin primes and factorization.
func sieve(_ limit: Int) -> [Int] {
    var isPrime = Array(repeating: true, count: limit + 1)
    isPrime[0] = false
    if limit >= 1 { isPrime[1] = false }
    var i = 2
    while i * i <= limit {
        if isPrime[i] {
            for j in stride(from: i * i, through: limit, by: i) {
                isPrime[j] = false
            }
        }
        i += 1
    }
    return (0...limit).filter { isPrime[$0] }
}

func factorize(_ number: Int) -> [Int] {
    var n = number
    var f = 2
    var out: [Int] = []
    while f * f <= n {
        while n % f == 0 {
            out.append(f)
            n /= f
        }
        f += 1
    }
    if n > 1 { out.append(n) }
    return out
}

// Ownership: Swift copies here; rustyswift moves, so the program says `copy` (valid Swift 5.9+ on locals).
func run() {
    let ps = sieve(100)
    print(ps)
    print(ps.count, ps.last!)
    let twins = zip(copy ps, ps.dropFirst()).filter { $1 - $0 == 2 }.map { "(\($0.0), \($0.1))" }
    print(twins.joined(separator: " "))
    print(sieve(1000).count)
    print(factorize(360), factorize(97), factorize(1001))
}

run()
