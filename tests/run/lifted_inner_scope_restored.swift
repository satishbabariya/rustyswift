func demo() {
    var a = 0
    var b = 100
    func go(_ n: Int) { if n > 0 { a += 1; go(n - 1) } }
    do {
        func go(_ n: Int) { if n > 0 { b += 1; go(n - 1) } }
        go(2)
    }
    go(3)
    print(a, b)
}
demo()
