// error: 'async' call in a function that does not support concurrency
// not-error: E0728
// not-error: Future
func fetch() async -> Int { 1 }
func total() -> Int {
    return fetch() + 1
}
print(total())
