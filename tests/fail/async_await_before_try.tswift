// error: 'try' must precede 'await'
func fetch() async throws -> Int { 1 }
func total() async throws -> Int {
    return await try fetch()
}
print(try await total())
