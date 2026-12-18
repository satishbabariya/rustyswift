struct Counter { var n = 0; mutating func hit() { n += 1 } }
func generic<T: Comparable>(_ xs: [T]) -> Int {
    var count = 0
    func first(_ i: Int) {
        func second(_ j: Int) { if j > 0 { count += 1; second(j - 1) } }
        if i > 0 { second(i); first(i - 1) }
    }
    first(xs.count)
    return count
}
func demo() {
    let x = 3
    func go(_ n: Int) -> Int {
        if n == 0 { return x }
        do { let x = 100; if n > 50 { print(x) } }
        return go(n - 1)
    }
    print(go(2))
    do {
        let go: (Int) -> Int = { $0 + 1 }
        print(go(5))
    }
    print(go(1))
    let k = 3
    func walk(_ n: Int) -> Int { n == 0 ? k : walk(n - 1) }
    func run() -> Int { walk(2) }
    print(run())
    var c = Counter()
    let tick: () -> Void = { c.hit() }
    tick(); tick()
    print(c.n)
    var total = 0
    let add: () -> Int = { let helper = { 1 }; total += helper(); return total }
    _ = add()
    print(add())
    print(generic([3, 1, 2]))
}
demo()
