// error: this nested function cannot use the enclosing function's locals
// not-error: closure form
// not-error: fn item
func outer(_ x: Int) -> Int {
    func go<T>(_ n: Int, _ t: T) -> Int { n == 0 ? x : go(n - 1, t) }
    return go(2, "a")
}
print(outer(1))
