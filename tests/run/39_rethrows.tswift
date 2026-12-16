// rethrows and throwing closure literals (#47)
enum E: Error { case bad }
func apply(_ x: Int, _ f: (Int) throws -> Int) rethrows -> Int { try f(x) }
print(apply(2) { $0 * 2 })
do {
    _ = try apply(2) { _ in throw E.bad }
} catch {
    print("caught \(error)")
}
func double(_ x: Int) -> Int { x * 2 }
print(apply(5, double))
func check(_ x: Int) throws -> Int { if x > 3 { throw E.bad }; return x }
print(try apply(3, check))
print((try? apply(4, check)) == nil)
struct Box2 {
    var v: Int
    func map(_ f: (Int) throws -> Int) rethrows -> Box2 { Box2(v: try f(v)) }
}
print(Box2(v: 1).map { $0 + 1 }.v)
let t = try? Box2(v: 9).map { x in try check(x) }
print(t == nil)
