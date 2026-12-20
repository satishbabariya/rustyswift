/// The data model every format writes.
indirect enum Node: Equatable, CustomStringConvertible {
    case null
    case bool(Bool)
    case int(Int)
    case double(Double)
    case string(String)
    case array([Node])
    case object([(String, Node)])

    static func == (a: Node, b: Node) -> Bool {
        switch (a, b) {
        case (.null, .null): return true
        case let (.bool(x), .bool(y)): return x == y
        case let (.int(x), .int(y)): return x == y
        case let (.double(x), .double(y)): return x == y
        case let (.string(x), .string(y)): return x == y
        case let (.array(x), .array(y)): return x == y
        case let (.object(x), .object(y)):
            return x.count == y.count && zip(x, y).allSatisfy { $0.0 == $1.0 && $0.1 == $1.1 }
        default: return false
        }
    }

    var description: String { JSONEncoder().encode(self) }

    subscript(key: String) -> Node? {
        guard case let .object(fields) = self else { return nil }
        return fields.first { $0.0 == key }?.1
    }
}

/// Something that can write itself as a `Node`.
protocol Serializable {
    func serialized() -> Node
}

/// Something that can be read back from a `Node`.
protocol Deserializable {
    init?(from value: Node)
}

typealias Codec = Serializable & Deserializable

extension Int: Codec {
    func serialized() -> Node { .int(self) }
    init?(from value: Node) {
        guard case let .int(n) = value else { return nil }
        self = n
    }
}

extension String: Codec {
    func serialized() -> Node { .string(self) }
    init?(from value: Node) {
        guard case let .string(s) = value else { return nil }
        self = s
    }
}

extension Bool: Codec {
    func serialized() -> Node { .bool(self) }
    init?(from value: Node) {
        guard case let .bool(b) = value else { return nil }
        self = b
    }
}

extension Double: Codec {
    func serialized() -> Node { .double(self) }
    init?(from value: Node) {
        switch value {
        case let .double(d): self = d
        case let .int(n): self = Double(n)
        default: return nil
        }
    }
}

extension Optional: Serializable where Wrapped: Serializable {
    func serialized() -> Node { map { $0.serialized() } ?? .null }
}

extension Array: Serializable where Element: Serializable {
    func serialized() -> Node { .array(map { $0.serialized() }) }
}

extension Dictionary: Serializable where Key == String, Value: Serializable {
    func serialized() -> Node { .object(keys.sorted().map { ($0, self[$0]!.serialized()) }) }
}
