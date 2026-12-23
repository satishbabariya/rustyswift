// Property wrappers on `static` properties of structs, enums, classes and extensions: each is
// initialized the first time it is used, as every static; `T.x`, `Self.x`, a bare `x` inside the
// type, a subclass's `Sub.x`, `T.$x`, compound assignment and `&T.x`
@propertyWrapper
struct Clamped {
    private var value: Int
    let range: ClosedRange<Int>
    init(wrappedValue: Int, _ range: ClosedRange<Int>) {
        print("making Clamped(\(wrappedValue))")
        self.range = range
        value = min(max(wrappedValue, range.lowerBound), range.upperBound)
    }
    var wrappedValue: Int {
        get { value }
        set { value = min(max(newValue, range.lowerBound), range.upperBound) }
    }
    var projectedValue: ClosedRange<Int> { range }
}

@propertyWrapper
struct Logged<Value> {
    private var stored: Value
    var projectedValue: [String] = []
    init(wrappedValue: Value) { stored = wrappedValue }
    var wrappedValue: Value {
        get { stored }
        set { projectedValue.append("\(stored) -> \(newValue)"); stored = newValue }
    }
}

func addTen(_ n: inout Int) { n += 10 }

struct Settings {
    @Clamped(1...9) static var volume = 5
    @Logged static var names: [String] = []
    static func louder() {
        volume += 3
        Self.volume += 1
        names.append("louder")
    }
}

enum Counter {
    @Logged static var value = 0
    static func tick() { value += 1 }
}

class Base {
    @Clamped(0...100) static var shared = 50
    class func describe() -> String { "\(shared) in \($shared)" }
}
final class Derived: Base {
    static func bump() { shared += 1 }
}

struct Outer {
    struct Inner {
        @Logged static var hits = 0
    }
    static func hit() { Inner.hits += 1 }
}

extension Settings {
    @Logged static var theme = "light"
}

print("start")
print(Settings.volume)
Settings.louder()
print(Settings.volume, Settings.$volume, Settings.names, Settings.$names)
addTen(&Settings.volume)
print(Settings.volume)
Counter.tick()
Counter.tick()
print(Counter.value, Counter.$value)
print("before Base")
Base.shared += 70
print(Base.describe())
Settings.theme = "dark"
print(Settings.theme, Settings.$theme)
Derived.shared -= 50
Derived.bump()
print(Base.shared, Derived.shared)
Outer.hit()
Outer.hit()
print(Outer.Inner.hits, Outer.Inner.$hits)
