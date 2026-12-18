func outer() -> Int {
    let k = 3
    func go(_ n: Int) -> Int { n == 0 ? k : go(n - 1) }
    return go(2)
}
print(outer())
