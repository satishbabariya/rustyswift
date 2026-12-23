// Overridable generic methods of an `open` class hierarchy: a log formatter with generic
// `field` and `entry` methods, overridden at several levels and called through the base class.

public protocol LogValue {
    var rendered: String { get }
}

struct Millis: LogValue {
    let ms: Int
    var rendered: String { "\(ms)ms" }
}

struct Path: LogValue {
    let parts: [String]
    var rendered: String { "/" + parts.joined(separator: "/") }
}

open class Formatter {
    public init() {}
    open func name() -> String { "plain" }
    open func field<V: CustomStringConvertible>(_ key: String, _ value: V) -> String {
        key + "=" + value.description
    }
    open func entry<V: LogValue>(_ label: String, _ value: V) -> String {
        label + ": " + value.rendered
    }
    open func pair<A: CustomStringConvertible, B: LogValue>(_ a: A, _ b: B) -> String {
        field("a", a) + " " + entry("b", b)
    }
}

class Quoted: Formatter {
    override func name() -> String { "quoted" }
    override func field<V: CustomStringConvertible>(_ key: String, _ value: V) -> String {
        key + "=\"" + value.description + "\""
    }
}

class Bracketed: Quoted {
    override func name() -> String { "bracketed" }
    override func entry<V: LogValue>(_ label: String, _ value: V) -> String {
        "[" + super.entry(label, value) + "]"
    }
}

final class Upper: Bracketed {
    override func field<V: CustomStringConvertible>(_ key: String, _ value: V) -> String {
        super.field(key.uppercased(), value)
    }
    override func pair<A: CustomStringConvertible, B: LogValue>(_ a: A, _ b: B) -> String {
        "<" + super.pair(a, b) + ">"
    }
}

func report(_ f: Formatter) -> [String] {
    [
        f.field("status", 200),
        f.field("ratio", 0.25),
        f.field("user", "ann"),
        f.entry("took", Millis(ms: 42)),
        f.entry("at", Path(parts: ["api", "v1"])),
        f.pair(true, Millis(ms: 7)),
    ]
}

let formatters: [Formatter] = [Formatter(), Quoted(), Bracketed(), Upper()]
for f in formatters {
    print(f.name() + ":")
    for line in report(f) {
        print("  " + line)
    }
}

// a value of a subclass type calls the same overrides
let u = Upper()
print(u.field("id", 9), u.entry("p", Path(parts: [])))
