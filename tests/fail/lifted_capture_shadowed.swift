// error: `go` uses the outer `x`, which a local `x` shadows here
func demo() {
    let x = 3
    func go(_ n: Int) -> Int { n == 0 ? x : go(n - 1) }
    do { let x = 100; print(go(1), x) }
}
demo()
