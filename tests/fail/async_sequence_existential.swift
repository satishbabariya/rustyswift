// error: a protocol with 'async' requirements cannot be used as 'any AsyncSequence' yet
func count(_ s: any AsyncSequence) async throws -> Int {
    var n = 0
    for try await _ in s {
        n += 1
    }
    return n
}
