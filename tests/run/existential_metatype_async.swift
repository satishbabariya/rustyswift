// Async static and initializer requirements called on `any P.Type`.
protocol Loader {
    init(loading n: Int) async
    static func fetch(_ id: Int) async -> String
    static func fetchMany(_ n: Int) async throws -> [Int]
    static func fresh() async -> Self
    var n: Int { get }
}
struct Bad: Error {}
struct Disk: Loader {
    let n: Int
    init(loading n: Int) async { self.n = n * 2 }
    static func fetch(_ id: Int) async -> String { "disk \(id)" }
    static func fetchMany(_ n: Int) async throws -> [Int] { if n < 0 { throw Bad() }; return Array(0..<n) }
    static func fresh() async -> Disk { Disk(n: 0) }
    init(n: Int) { self.n = n }
}
final class Net: Loader {
    let n: Int
    init(loading n: Int) async { self.n = n * 3 }
    init(n: Int) { self.n = n }
    static func fetch(_ id: Int) async -> String { "net \(id)" }
    static func fetchMany(_ n: Int) async throws -> [Int] { [n] }
    static func fresh() async -> Net { Net(n: 7) }
}
func run(_ ls: [any Loader.Type]) async {
    for l in ls {
        let x = await l.init(loading: 5)
        let many = (try? await l.fetchMany(2)) ?? []
        let bad = (try? await l.fetchMany(-1)) == nil
        print(l, x.n, await l.fetch(1), many, bad, await l.fresh().n)
    }
}
await run([Disk.self, Net.self])
let xs: [any Loader] = [Disk(n: 1)]
print(await type(of: xs[0]).fetch(9))
