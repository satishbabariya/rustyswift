// error: expression is 'async' but is not marked with 'await'
// not-error: Future
func fetch() async -> Int { 1 }
func total() async -> Int {
    let x = fetch()
    return x + 1
}
print(await total())
