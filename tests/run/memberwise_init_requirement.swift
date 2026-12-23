// An initializer requirement met by a struct's implicit memberwise initializer, as in Swift: its
// labels are the stored properties' (a `let` with a value is not one), and it meets a throwing,
// failable or `async` requirement too.
protocol Pt { init(x: Int, y: Int); var x: Int { get } }
protocol Named { init(name: String) throws; var name: String { get } }
protocol Maybe { init?(name: String) }
protocol Slow { init(value: Int) async; var value: Int { get } }
struct P2: Pt { var x: Int; var y: Int }
struct P3 { let x: Int; let y: Int; let w = 9 }
extension P3: Pt {}
struct Tag: Named, Maybe { var name: String }
struct Box<T>: Slow { var value: Int; let extra: [T] = [] }
public struct Pub: Pt { public var x: Int; var y: Int }
func mk<T: Pt>(_ t: T.Type) -> T { T(x: 1, y: 2) }
func nm<T: Named>(_ t: T.Type) -> String { (try? T(name: "n").name) ?? "-" }
func mb<T: Maybe>(_ t: T.Type) -> Bool { T(name: "m") != nil }
func sl<T: Slow>(_ t: T.Type) async -> Int { await T(value: 4).value }
print(mk(P2.self).x, mk(P3.self).y, P3(x: 1, y: 2).w, mk(Pub.self).x)
print(nm(Tag.self), mb(Tag.self), Tag(name: "a").name)
print(await sl(Box<Int>.self))
let ts: [any Pt.Type] = [P2.self, P3.self]
for t in ts { print(t.init(x: 5, y: 6).x) }

protocol Q: Pt { func sum() -> Int }
struct Pair: Q { var x: Int; var y: Int; func sum() -> Int { x + y } }
func total<T: Q>(_ t: T.Type) -> Int { T(x: 1, y: 2).sum() }
print(total(Pair.self))
