// `Sendable` classes (`Arc`s) wherever Swift takes a class object: as `AnyObject` (identity,
// `as?`, `weak` and `unowned` `AnyObject`), conforming to a class-constrained protocol that does
// not refine `Sendable`, and as errors (`throw`, `catch let e as C`, `as?`, typed throws,
// `Result`).

protocol Closable: AnyObject {
    var label: String { get }
    func close() -> String
}

final class Token: Sendable, CustomStringConvertible {
    let id: Int
    init(id: Int) { self.id = id }
    var description: String { "Token(\(id))" }
    deinit { print("deinit token \(id)") }
}

final class Handle: Closable, Sendable {
    let label: String
    init(label: String) { self.label = label }
    func close() -> String { "closed \(label)" }
}

final class Plain: Closable {
    let label = "plain"
    func close() -> String { "closed plain" }
}

final class Failure: Error, Sendable {
    let code: Int
    init(code: Int) { self.code = code }
}

func objects() {
    let t = Token(id: 1)
    let o: AnyObject = t
    print(o === t, o is Token, (o as? Token)?.id ?? -1, o is Handle)
    var all: [AnyObject] = [t, Plain(), Handle(label: "h")]
    print(all.count, all[0] === t, all.compactMap { $0 as? Token }.count)
    weak var w: AnyObject? = o
    print(w != nil, w === t)
    all.removeAll()
    print(w != nil)
    print(ObjectIdentifier(o) == ObjectIdentifier(t))
}

func protocols() {
    let items: [any Closable] = [Handle(label: "a"), Plain(), Handle(label: "b")]
    print(items.map { $0.close() }, items.map { $0.label })
    print(items[0] is Handle, (items[2] as? Handle)?.label ?? "none", items[1] is Handle)
    weak var first: (any Closable)? = items[0]
    print(first?.label ?? "nil")
}

func fails(_ n: Int) throws -> Int {
    if n < 0 { throw Failure(code: n) }
    return n * 2
}

func errors() {
    do {
        print(try fails(2))
        print(try fails(-3))
    } catch let f as Failure {
        print("caught Failure", f.code)
    } catch {
        print("other", error)
    }
    do {
        _ = try fails(-1)
    } catch {
        print("as?", (error as? Failure)?.code ?? 0, error is Failure)
    }
    let r: Result<Int, Error> = Result { try fails(-7) }
    switch r {
    case .success(let v): print("ok", v)
    case .failure(let e): print("failure", (e as? Failure)?.code ?? 0)
    }
}

final class Holder {
    weak var any: AnyObject?
    unowned let owner: AnyObject
    init(_ o: AnyObject) { any = o; owner = o }
}
func typed(_ n: Int) throws(Failure) -> Int {
    if n < 0 { throw Failure(code: n) }
    return n
}
func lifetimes() {
    var t: Token? = Token(id: 7)
    let keep = Token(id: 8)
    let h = Holder(keep)
    weak var w: AnyObject? = t
    print(w != nil, (w as? Token)?.id ?? 0, (h.owner as? Token)?.id ?? 0)
    t = nil
    print(w == nil, h.any === keep)
}
func result(_ n: Int) -> Result<Int, Failure> {
    n < 0 ? .failure(Failure(code: n)) : .success(n)
}

func typedErrors() {
    do {
        _ = try typed(-2)
    } catch {
        print("typed", error.code)
    }
    if case .failure(let f) = result(-4) { print("result", f.code) }
    switch result(-5) {
    case .success(let v): print("value", v)
    case .failure(let f): print("switch", f.code)
    }
    let r2 = Result<Int, Failure>.success(3)
    print((try? r2.get()) ?? 0)
}

objects()
protocols()
errors()
lifetimes()
typedErrors()
print("done")
