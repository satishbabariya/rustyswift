// Static requirements met by the classes of a hierarchy: `class` members overridden by a
// subclass, `static` ones, and a superclass's `static let`; through `T: P`, `any P` and
// `any P.Type`.
protocol Kind {
    static var kind: String { get }
    static func describe(_ n: Int) -> String
    static func twice(_ n: Int) -> Int
    var name: String { get }
}
class Base: Kind {
    class var kind: String { "base" }
    class func describe(_ n: Int) -> String { "base \(n)" }
    static func twice(_ n: Int) -> Int { n * 2 }
    var name: String { "b" }
}
class Sub: Base {
    override class var kind: String { "sub" }
    override class func describe(_ n: Int) -> String { "sub \(n)" }
}
final class Leaf: Sub {}
func show<T: Kind>(_ t: T.Type) -> String { "\(T.kind) \(t.describe(1)) \(T.twice(3))" }
print(show(Base.self), show(Sub.self), show(Leaf.self))
let xs: [any Kind] = [Base(), Sub(), Leaf()]
for x in xs { print(type(of: x).kind, x.name) }
let ks: [any Kind.Type] = [Base.self, Sub.self, Leaf.self]
for k in ks { print(k.kind, k.describe(2)) }

// a hierarchy without overridable type members: stored and computed statics
protocol Sized2 { static var unit: String { get }; static var size: Int { get }; func tag() -> String }
extension Sized2 { func tag() -> String { "\(Self.unit)#\(Self.size)" } }
class Box: Sized2 { static let unit = "box"; static var size: Int { 1 } }
class Crate: Box {}
func measure<T: Sized2>(_ t: T) -> String { "\(T.unit) \(T.size) \(t.tag())" }
print(measure(Box()), measure(Crate()))
let boxes: [any Sized2] = [Box(), Crate()]
for b in boxes { print(b.tag()) }
let u0: any Sized2.Type = Box.self
let u1: any Sized2.Type = Crate.self
for u in [u0, u1] { print(u, u.unit, u.size) }

// with an initializer requirement
protocol Make { init(n: Int); static var label: String { get }; var n: Int { get } }
class Part: Make { let n: Int; required init(n: Int) { self.n = n }; static let label = "L" }
class Bolt: Part {}
func make(_ t: any Make.Type, _ n: Int) -> any Make { t.init(n: n) }
let m = make(Bolt.self, 3)
print(m.n, type(of: m), Bolt.label, type(of: m).label)

// `Self` in a protocol extension: the type the value had when it became an `any P` (`Base`
// for `let b: Base = Pen()`), and the object's own class when it is made through a metatype
protocol Named { init(n: Int); static var title: String { get } }
extension Named { func heading() -> String { "[\(Self.title)]" } }
class Tool: Named { required init(n: Int) {}; class var title: String { "tool" } }
class Pen: Tool { override class var title: String { "pen" } }
let pt: any Named.Type = Pen.self
let made = pt.init(n: 1)
let tool: Tool = Pen(n: 2)
let erased: any Named = tool
let again = type(of: erased).init(n: 3)
print(made.heading(), erased.heading(), again.heading(), type(of: erased).title)
