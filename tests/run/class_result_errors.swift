// A class used as an error, carried by a `Result` (`try r.get()`) or thrown by a
// `throws(E)` function, propagates to an untyped `catch`, where `as` / `as?` gets the object
// back; a typed `catch` keeps it as it is.
class AppError: Error { var message: String { "app" } }
final class NotFound: AppError { let key: String; init(_ k: String) { key = k }; override var message: String { "missing \(key)" } }
func lookup(_ k: String) -> Result<Int, AppError> { k == "a" ? .success(1) : .failure(NotFound(k)) }
func load(_ k: String) throws(AppError) -> Int { if k != "a" { throw NotFound(k) }; return 2 }
func use(_ k: String) throws -> Int {
    defer { print("defer", k) }
    let a = try lookup(k).get()
    let b = try load(k)
    return a + b
}
do { print(try use("a")); print(try use("b")) } catch let e as AppError { print(e.message) } catch { print("other") }
print((try? lookup("z").get()) ?? -1)
print((try? load("z")) ?? -2)
let rs = [lookup("a"), lookup("q")]
do {
    let vs = try rs.map { try $0.get() }
    print(vs)
} catch { print("map:", (error as? AppError)?.message ?? "?") }
print(try lookup("a").get())
do { _ = try load("x") } catch { print("typed:", error.message) }
func rethrown() throws -> Int { try lookup("r").get() }
do { _ = try rethrown() } catch { print("rethrown:", (error as? NotFound)?.key ?? "?") }
