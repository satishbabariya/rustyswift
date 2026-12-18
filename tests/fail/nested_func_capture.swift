// error: this nested function cannot use the enclosing function's locals
// not-error: closure form
// not-error: fn item
func outer(_ f: (Int) -> Int) -> Int {
    func go(_ n: Int) -> Int { n == 0 ? f(0) : go(n - 1) }
    return go(2)
}
print(outer { $0 + 1 })
