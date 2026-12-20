// `open` generic methods dispatch through a slot that takes their type parameters erased
// (#423), so another module's subclass can override them (tests/modules/packages/CopiersApp).
// The same slot serves the classes of one module.

public protocol Labeled { var label: String { get } }
public protocol Titled: CustomStringConvertible { var title: String { get } }
public protocol Counter {
    var count: Int { get set }
    mutating func bump() -> Int
}

struct Tag: Labeled { let label: String }
struct Page: Titled {
    let title: String
    var description: String { "Page(\(title))" }
}
struct Clicks: Counter {
    var count = 0
    mutating func bump() -> Int { count += 1; return count }
}
final class Owner: Labeled {
    let label = "owner"
}

open class Doc {
    public init() {}
    open func kind() -> String { "doc" }
    open func stamp<T: CustomStringConvertible>(_ t: T) -> String { kind() + "#" + t.description }
    open func tag<T: Labeled>(_ t: T, times n: Int) -> String { String(repeating: t.label, count: n) }
    open func headline<T: Titled>(_ t: T) -> String { "\(t): " + t.title }
    open func tally<C: Counter>(_ c: C) -> Int {
        var c = c
        _ = c.bump()
        c.count += 10
        return c.bump()
    }
    open func both<A: CustomStringConvertible, B: Labeled>(_ a: A, _ b: B) -> String { "\(a)/\(b.label)" }
    // a shape without a slot keeps the closed-world dispatch
    open func twice<T: CustomStringConvertible>(_ t: T) -> [T] { [t, t] }
}

class Memo: Doc {
    override func kind() -> String { "memo" }
    override func stamp<T: CustomStringConvertible>(_ t: T) -> String { "memo " + super.stamp(t) }
    override func tag<T: Labeled>(_ t: T, times n: Int) -> String { "<" + super.tag(t, times: n) + ">" }
    override func tally<C: Counter>(_ c: C) -> Int { 100 + super.tally(c) }
    override func twice<T: CustomStringConvertible>(_ t: T) -> [T] { [t] }
}

class Note: Memo {
    override func stamp<T: CustomStringConvertible>(_ t: T) -> String { "note(\(t)) " + super.stamp(t) }
    override func headline<T: Titled>(_ t: T) -> String { "NOTE " + super.headline(t) }
    override func both<A: CustomStringConvertible, B: Labeled>(_ a: A, _ b: B) -> String { "note " + super.both(a, b) }
}

final class Sticky: Note {}

let docs: [Doc] = [Doc(), Memo(), Note(), Sticky()]
for d in docs {
    print(d.stamp(7), "|", d.stamp("x"), "|", d.stamp(1.5))
    print(d.tag(Tag(label: "t"), times: 2), d.tag(Owner(), times: 1))
    print(d.headline(Page(title: "p")), d.tally(Clicks()))
    print(d.both(2.5, Tag(label: "b")), d.twice(3))
}

// a generic function calls the method on its own type parameter
func stampAll<D: Doc>(_ ds: [D], _ v: Int) -> [String] { ds.map { $0.stamp(v) } }
print(stampAll([Note(), Note()], 9))
let n = Note()
print(n.stamp(Page(title: "q")))

// a generic class: a subclass that fixes its parameter overrides a method that uses it
open class Box<V> {
    public let v: V
    public init(_ v: V) { self.v = v }
    open func show<T: CustomStringConvertible>(_ t: T, _ w: V) -> String { "box \(t)" }
}
class IntBox: Box<Int> {
    override func show<T: CustomStringConvertible>(_ t: T, _ w: Int) -> String { "int \(w + v) " + super.show(t, w) }
}
class Wrapped<V>: Box<V> {
    override func show<T: CustomStringConvertible>(_ t: T, _ w: V) -> String { "wrapped " + super.show(t, w) }
}
let boxes: [Box<Int>] = [Box(1), IntBox(2), Wrapped(3)]
for b in boxes {
    print(b.show("s", 5), b.show(b.v, b.v))
}
