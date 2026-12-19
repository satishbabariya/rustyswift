// Assigning `static` computed properties (`T.s = v`, `T.s += v`, `Self.s`, a bare `s` in a static
// method, `&T.s`, a mutating method on one), and inherited statics used bare in a subclass's
// static method: the change lands in the one storage the base class declares
struct Counter {
    static var raw = 1
    static var value: Int {
        get { raw }
        set { print("set \(newValue)"); raw = newValue }
    }
    static func twice() { value += 1; Self.value = value * 2; Counter.value -= 1 }
}

Counter.value = 5
Counter.value += 1
print(Counter.value, Counter.raw)
Counter.twice()
print(Counter.value)

func bump(_ x: inout Int) { x += 100 }
bump(&Counter.value)
print(Counter.raw)

struct Log {
    static var store: [String] = []
    static var lines: [String] {
        get { store }
        set { store = newValue }
    }
    static func add(_ s: String) { lines.append(s); Self.lines.append(s + "!") }
}
Log.lines.append("a")
Log.add("b")
Log.lines[0] += "+"
print(Log.store)

enum Mode {
    static var raw = "a"
    static var name: String {
        get { raw.uppercased() }
        set { raw = newValue.lowercased() }
    }
}
extension Mode {
    static func grow() { name += "B"; name.append("C") }
}
Mode.grow()
print(Mode.raw, Mode.name)

struct Box { var v: Int; mutating func inc() { v += 1 } }

class Base {
    static var n = 1
    static var shared = Box(v: 1)
    class var doubled: Int {
        get { n * 2 }
        set { n = newValue / 2 }
    }
}
class Mid: Base {
    static func touch() {
        n += 1
        shared.v += 1
        shared.v *= 10
        shared.inc()
        bump(&n)
        bump(&shared.v)
        doubled += 2
    }
}
final class Leaf: Mid {
    static func again() { n += 1000; shared.v -= 1; shared = Box(v: shared.v * 2) }
}

Mid.touch()
print(Base.n, Base.shared.v, Mid.n, Leaf.shared.v)
Leaf.again()
print(Base.n, Base.shared.v)
Leaf.n += 1
Leaf.shared.v += 1
Leaf.doubled = 10
print(Base.n, Base.shared.v)
