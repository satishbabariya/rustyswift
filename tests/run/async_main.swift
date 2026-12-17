// `@main` with an `async throws` entry point: the executor runs `App.main()`.
enum LoadError: Error {
    case missing(String)
}

func load(_ key: String) async throws -> Int {
    guard key.count < 6 else { throw LoadError.missing(key) }
    return key.count
}

@main
struct App {
    static func main() async throws {
        let a = try await load("one")
        print("loaded \(a)")
        do {
            _ = try await load("seventh")
        } catch LoadError.missing(let k) {
            print("missing \(k)")
        }
        print(try await load("four") + load("two"))
    }
}
