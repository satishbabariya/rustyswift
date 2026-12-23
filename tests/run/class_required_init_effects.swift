// Failable, throwing and async `required` initializers called through a metatype (#553).
enum BuildError: Error { case bad(String) }
class Shape {
    let size: Int
    required init() { size = 0 }
    required init?(size: Int) {
        if size < 0 { return nil }
        self.size = size
    }
    required init(checked: Int) throws {
        if checked > 100 { throw BuildError.bad("too big") }
        size = checked
    }
    class func name() -> String { "shape" }
    func show() -> String { "\(Self.name())(\(size))" }
}
class Triangle: Shape {
    required init() { super.init() }
    required init?(size: Int) {
        if size == 7 { return nil }
        super.init(size: size)
    }
    required init(checked: Int) throws {
        try super.init(checked: checked * 2)
    }
    override class func name() -> String { "triangle" }
}
final class Right: Triangle {}
let types: [Shape.Type] = [Shape.self, Triangle.self, Right.self]
for t in types {
    print(t.init(size: 3)?.show() ?? "nil", t.init(size: 7)?.show() ?? "nil", t.init(size: -1)?.show() ?? "nil")
    do {
        print(try t.init(checked: 5).show())
        print(try t.init(checked: 60).show())
    } catch {
        print("error:", error)
    }
}
class Loader {
    let name: String
    required init(name: String) async {
        self.name = name
    }
    required init?(code: Int) async throws {
        if code < 0 { return nil }
        if code > 9 { throw LoadError.tooBig }
        name = "code\(code)"
    }
    class func kind() -> String { "loader" }
    class func make(_ n: String) async -> Loader { await Self(name: n) }
    class func fromCode(_ c: Int) async -> Loader? { try? await Self(code: c) }
}
enum LoadError: Error { case tooBig }
final class Cache: Loader {
    required init(name: String) async {
        await super.init(name: "cache " + name)
    }
    required init?(code: Int) async throws {
        try await super.init(code: code + 1)
    }
    override class func kind() -> String { "cache" }
}
let ls: [Loader.Type] = [Loader.self, Cache.self]
for l in ls {
    let a = await l.init(name: "x")
    print(type(of: a), a.name)
    print(await l.make("y").name, await l.fromCode(3)?.name ?? "nil", await l.fromCode(-5)?.name ?? "nil")
    do {
        let b = try await l.init(code: 9)
        print(b?.name ?? "nil")
    } catch {
        print("error", error)
    }
}
