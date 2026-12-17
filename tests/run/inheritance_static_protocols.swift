// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// Generic and `async` methods of a class hierarchy as protocol witnesses (#346): the protocol is
// not dyn-compatible, so the classes conform through `impl P for Rc<X>`, which calls the slots and
// entries that dispatch the members.
protocol Loader {
    func load() async -> String
    func tag<T: CustomStringConvertible>(_ t: T) -> String
    func plainName() -> String
    var id: Int { get }
}
class Base: Loader {
    let id: Int
    init(id: Int) { self.id = id }
    func load() async -> String { "base" }
    func tag<T: CustomStringConvertible>(_ t: T) -> String { "b" + t.description }
    func plainName() -> String { "Base" }
    func both() async -> String { (await load()) + "/" + plainName() }
}
class Mid: Base {
    override func load() async -> String { "mid " + (await super.load()) }
    override func plainName() -> String { "Mid" }
}
final class Leaf: Mid {
    override func tag<T: CustomStringConvertible>(_ t: T) -> String { "leaf " + super.tag(t) }
}
func use<L: Loader>(_ l: L) async -> String { (await l.load()) + " " + l.tag(1) + " " + l.plainName() + " " + String(l.id) }
let xs: [Base] = [Base(id: 1), Mid(id: 2), Leaf(id: 3)]
for x in borrow xs {
    print(await use(copy x))
    print(await x.load(), x.tag("s"), await x.both())
}
print(await use(Leaf(id: 4)))
let m = Mid(id: 5)
print(await m.load(), m.plainName())
protocol Speaker {
    func speak() async -> String
    func echo<T>(_ t: T) -> T
}
protocol Named {
    var title: String { get }
    func shout<T: CustomStringConvertible>(_ t: T) -> String
}
class Animal {
    func speak() async -> String { "..." }
    func echo<T>(_ t: T) -> T { t }
}
class Dog: Animal, Speaker {
    override func speak() async -> String { "woof" }
}
final class Puppy: Dog {
    override func speak() async -> String { "yip " + (await super.speak()) }
}
final class Cat: Animal, Named {
    var title: String { "cat" }
    func shout<T: CustomStringConvertible>(_ t: T) -> String { title + "!" + t.description }
}
class Box<T>: Named {
    let v: T
    init(v: T) { self.v = v }
    var title: String { "box" }
    func shout<U: CustomStringConvertible>(_ u: U) -> String { title + u.description }
}
final class IntBox: Box<Int> {
    override var title: String { "int" + String(v) }
}
func talk<S: Speaker>(_ s: S) async -> String { (await s.speak()) + String(s.echo(1)) }
func name<N: Named>(_ n: N) -> String { n.title + " " + n.shout(2) }
let dogs: [Dog] = [Dog(), Puppy()]
for d in borrow dogs { print(await talk(copy d)) }
print(await talk(Puppy()), name(Cat()))
let bs: [Box<Int>] = [Box(v: 1), IntBox(v: 2)]
for b in borrow bs { print(name(copy b), b.shout("x")) }
print(name(IntBox(v: 3)))

// a class without a hierarchy conforms through `Rc<C>` too, generic requirement included
protocol Tagger {
    func tagged<T: CustomStringConvertible>(_ t: T) -> String
}
final class Plain: Tagger {
    func tagged<T: CustomStringConvertible>(_ t: T) -> String { "plain " + t.description }
}
func tagWith<G: Tagger>(_ g: G) -> String { g.tagged(5) }
print(tagWith(Plain()))
