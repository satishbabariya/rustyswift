// `async let`: child tasks that run while the parent continues; a use awaits the value.
enum FetchError: Error {
    case notFound(String)
}

func price(of item: String) async throws -> Int {
    await Task.yield()
    switch item {
    case "apple": return 3
    case "pear": return 4
    default: throw FetchError.notFound(item)
    }
}

func weight(_ n: Int) async -> Int {
    await Task.yield()
    return n * 10
}

func basket() async throws -> Int {
    async let a = price(of: "apple")
    async let p = price(of: "pear")
    async let w = weight(2)
    let total = try await a + p
    return total * (await w)
}

func lookup(_ item: String) async -> String {
    async let p = price(of: copy item)
    do {
        return "\(item): \(try await p)"
    } catch FetchError.notFound(let name) {
        return "no \(name)"
    } catch {
        return "error"
    }
}

print(try await basket())
print(await lookup("pear"))
print(await lookup("plum"))

async let x = weight(1)
async let y = weight(2)
print(await x + y, await x)
