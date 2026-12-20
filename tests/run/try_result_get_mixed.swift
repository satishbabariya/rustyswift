// `try r.get()` beside another throwing call in one `try` expression: the Result's `get()`
// throws too (with and without `defer`, under `try?` and `try!`, on either side)
enum AppError: Error { case notFound(String) }

func lookup(_ k: String) -> Result<Int, AppError> { k == "a" ? .success(1) : .failure(.notFound(k)) }
func load(_ k: String) throws(AppError) -> Int {
    if k != "a" { throw .notFound(k) }
    return 2
}
func plain(_ k: String) throws -> Int {
    if k != "a" { throw AppError.notFound(k) }
    return 3
}

func withDefer(_ k: String) throws -> Int {
    defer { print("defer", k) }
    return try lookup(k).get() + load(k)
}
func untyped(_ k: String) throws -> Int { return try lookup(k).get() + plain(k) }
func alone(_ k: String) throws -> Int { return try lookup(k).get() + 1 }
func reversed(_ k: String) throws -> Int { return try load(k) + lookup(k).get() }
func bound(_ k: String) throws -> Int {
    defer { print("bye", k) }
    let x = try load(k) - lookup(k).get()
    return x
}

do {
    print(try withDefer("a"), try untyped("a"), try alone("a"), try reversed("a"))
    print(try withDefer("b"))
} catch {
    print("caught", error)
}
print(try? lookup("a").get() + load("a"))
print(try? lookup("b").get() + load("a"))
print(try! lookup("a").get() * load("a"))
print((try? bound("a")) ?? -1, (try? bound("z")) ?? -1)
