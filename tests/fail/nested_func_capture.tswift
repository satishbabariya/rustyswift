// error: this nested function cannot use the enclosing function's locals
// not-error: closure form
// not-error: fn item
func outer() -> Int {
    let k = 3
    func go(_ n: Int) -> Int { n == 0 ? k : go(n - 1) }
    return go(2)
}
print(outer())
