// `try await`: the call is awaited, then its error propagates (`f().await?`).
enum NetError: Error {
    case timeout(Int)
    case refused
}

func fetch(_ id: Int) async throws -> String {
    if id == 0 { throw NetError.refused }
    if id > 100 { throw NetError.timeout(id) }
    return "item\(id)"
}

func fetchAll(_ ids: [Int]) async throws -> [String] {
    var out: [String] = []
    for id in ids {
        out.append(try await fetch(id))
    }
    return out
}

func describe(_ id: Int) async -> String {
    do {
        return try await fetch(id)
    } catch NetError.timeout(let n) {
        return "timeout \(n)"
    } catch {
        return "failed"
    }
}

print(try await fetchAll([1, 2, 3]))
print(await describe(7))
print(await describe(500))
print(await describe(0))
let maybe = try? await fetch(0)
print(maybe == nil)
let sure = try! await fetch(9)
print(sure)
do {
    _ = try await fetchAll([4, 0, 5])
} catch {
    print("caught \(error)")
}
