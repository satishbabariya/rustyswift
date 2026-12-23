// `@unchecked Sendable` classes and `nonisolated(unsafe)` (stage 6 of the multi-threaded
// concurrency proposal): a `@Sendable` closure may capture and change them, as in Swift.
final class Box: @unchecked Sendable {
    var n = 0
    let name: String = "b"
}
nonisolated(unsafe) var hits = 0
enum E { nonisolated(unsafe) static var s = 1 }
final class S: Sendable {
    nonisolated(unsafe) var x = 0
    let id = 7
}
class Open: @unchecked Sendable { var items: [Int] = [] }
actor A { nonisolated(unsafe) var c = 0 }
func f() {
    let b = Box()
    let t: @Sendable () -> Void = { b.n += 1; hits += 1 }
    t()
    t()
    let s = S()
    let u: @Sendable () -> Int = { s.x += 5; return s.x + s.id }
    print(b.n, hits, u(), E.s)
    let o = Open()
    let w: @Sendable (Int) -> Void = { o.items.append($0) }
    w(1); w(2)
    print(o.items)
    let a = A()
    a.c += 1
    print(a.c)
}
f()

// in an extension, and on a local variable
final class Tally { var marks = 0 }
extension Tally: @unchecked Sendable {}
func tally() -> Int {
    let t = Tally()
    nonisolated(unsafe) var local = 10
    let mark: @Sendable () -> Void = { t.marks += 1 }
    mark()
    local += t.marks
    return local
}
print(tally())
