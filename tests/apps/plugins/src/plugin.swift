/// What every plugin provides. `make` and `merged(with:)` are `Self` requirements.
protocol Plugin {
    static var id: String { get }
    static func make() -> Self
    var priority: Int { get }
    func handle(_ input: String) -> String?
    func merged(with other: Self) -> Self
    func describe() -> String
}

extension Plugin {
    /// Defaults: a plugin can override any of these.
    var priority: Int { 0 }
    func describe() -> String { "\(Self.id) (priority \(priority))" }
    func merged(with other: Self) -> Self { self }
    /// Not a requirement: always this version, whatever the conformer declares.
    func banner() -> String { "[\(Self.id)]" }
}

protocol Configurable: Plugin {
    var options: [String: String] { get set }
}

extension Configurable {
    mutating func set(_ key: String, _ value: String) { options[key] = value }
    func option(_ key: String) -> String { options[key] ?? "unset" }
}

struct Upper: Plugin {
    static let id = "upper"
    static func make() -> Upper { Upper() }
    func handle(_ input: String) -> String? {
        input.hasPrefix("!") ? String(input.dropFirst()).uppercased() : nil
    }
}

struct Reverse: Plugin {
    static let id = "reverse"
    var priority: Int { 5 }
    static func make() -> Reverse { Reverse() }
    func handle(_ input: String) -> String? {
        input.hasPrefix("~") ? String(input.dropFirst().reversed()) : nil
    }
    func describe() -> String { "reverse, the backwards one" }
}

struct Counter: Configurable {
    static let id = "counter"
    var options: [String: String] = [:]
    var seen = 0
    var priority: Int { Int(options["priority"] ?? "1") ?? 1 }
    static func make() -> Counter { Counter() }
    func handle(_ input: String) -> String? {
        input.hasPrefix("#") ? "\(input.count - 1) chars\(option("unit") == "unset" ? "" : " " + option("unit"))" : nil
    }
    func merged(with other: Counter) -> Counter {
        var c = self
        c.seen += other.seen
        for (k, v) in other.options { c.options[k] = v }
        return c
    }
}
