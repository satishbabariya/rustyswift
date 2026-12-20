// `async` initializer requirements met by the classes of a hierarchy: plain, failable and
// throwing, through `T: P` and `any P.Type`.
struct Bad: Error {}
protocol Loader {
    init(loading n: Int) async
    init?(maybe n: Int) async
    init(checked n: Int) async throws
    var n: Int { get }
}
class Base: Loader {
    let n: Int
    required init(loading n: Int) async { self.n = n }
    required init?(maybe n: Int) async { if n < 0 { return nil }; self.n = n }
    required init(checked n: Int) async throws { if n < 0 { throw Bad() }; self.n = n }
    func tag() -> String { "base" }
}
class Sub: Base { override func tag() -> String { "sub" } }
func load<T: Loader>(_ t: T.Type, _ n: Int) async -> Int { await T(loading: n).n }
func maybe<T: Loader>(_ t: T.Type, _ n: Int) async -> Int { await T(maybe: n)?.n ?? -1 }
func checked<T: Loader>(_ t: T.Type, _ n: Int) async -> T? { try? await T(checked: n) }
func anyChecked(_ t: any Loader.Type, _ n: Int) async throws -> any Loader { try await t.init(checked: n) }

@main struct Main {
    static func main() async {
        print(await load(Base.self, 1), await load(Sub.self, 2), await maybe(Sub.self, 3), await maybe(Base.self, -3))
        let b = await Sub(loading: 4)
        print(b.tag(), b.n)
        let ls: [any Loader.Type] = [Base.self, Sub.self]
        for l in ls {
            let x = await l.init(loading: 2)
            print(l, x.n, (x as? Base)?.tag() ?? "?")
        }
        if let s = await checked(Sub.self, 5) { print(s.n, s.tag()) }
        print(await checked(Base.self, -1) == nil)
        do {
            let x = try await anyChecked(Sub.self, 6)
            print(x.n, (x as! Base).tag())
            _ = try await anyChecked(Base.self, -2)
        } catch {
            print("caught", error)
        }
    }
}
