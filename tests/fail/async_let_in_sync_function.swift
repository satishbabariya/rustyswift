// error: 'async let' in a function that does not support concurrency
func f(_ x: Int) async -> Int { x }
func g() -> Int {
    async let a = f(1)
    return 0
}
print(g())
