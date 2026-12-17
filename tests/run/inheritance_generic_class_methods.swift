// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// Generic and `async` methods of generic classes in a hierarchy (#346): generic ones dispatched
// by the entry's downcasts, named with the class's parameters; `async` ones by a boxed-future slot.
class Box<T> {
    let value: T
    init(value: T) { self.value = value }
    func tag<U: CustomStringConvertible>(_ u: U) -> String { "box " + u.description }
    func pair<U>(_ u: U) -> (T, U) { (value, u) }
    func load() async -> T { value }
    func name() async -> String { "box" }
}

class Labeled<T>: Box<T> {
    let label: String
    init(value: T, label: String) { self.label = label; super.init(value: value) }
    override func tag<U: CustomStringConvertible>(_ u: U) -> String { label + " " + super.tag(u) }
    override func name() async -> String { "labeled " + (await super.name()) }
    override func pair<U>(_ u: U) -> (T, U) { super.pair(u) }
}

final class Starred<T>: Labeled<T> {
    override func tag<U: CustomStringConvertible>(_ u: U) -> String { "*" + super.tag(u) }
    override func load() async -> T { await super.load() }
}

class IntBox: Box<Int> {
    override func load() async -> Int { (await super.load()) + 100 }
    override func name() async -> String { "int" }
    override func tag<U: CustomStringConvertible>(_ u: U) -> String { "int " + super.tag(u) }
    func twice<U: CustomStringConvertible>(_ u: U) -> String { u.description + u.description }
}

final class SmallBox: IntBox {
    override func twice<U: CustomStringConvertible>(_ u: U) -> String { "small " + super.twice(u) }
}

let boxes: [Box<Int>] = [Box(value: 1), Labeled(value: 2, label: "l"), Starred(value: 3, label: "s"), IntBox(value: 4), SmallBox(value: 5)]
for b in borrow boxes {
    print(b.tag(7), b.pair("x").0, await b.load(), await b.name())
}
let ib: IntBox = SmallBox(value: 6)
print(ib.twice("t"), IntBox(value: 0).twice(1))
