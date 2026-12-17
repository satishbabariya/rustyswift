/// A JSON value. Objects keep their keys in source order.
public enum JSON: Equatable {
    case null
    case bool(Bool)
    case number(Double)
    case string(String)
    case array([JSON])
    case object([Member])

    public var isScalar: Bool {
        switch self {
        case .array, .object: return false
        default: return true
        }
    }

    public var kind: String {
        switch self {
        case .null: return "null"
        case .bool: return "bool"
        case .number: return "number"
        case .string: return "string"
        case .array: return "array"
        case .object: return "object"
        }
    }

    /// The member `key` of an object.
    public func member(_ key: String) -> JSON? {
        guard case .object(let members) = self else { return nil }
        for m in members where m.key == key {
            return copy m.value
        }
        return nil
    }

    /// The element `i` of an array.
    public func element(_ i: Int) -> JSON? {
        guard case .array(let items) = self else { return nil }
        if i < 0 || i >= items.count { return nil }
        return copy items[i]
    }

    public var count: Int {
        switch self {
        case .array(let items): return items.count
        case .object(let members): return members.count
        default: return 0
        }
    }

    public var doubleValue: Double? {
        if case .number(let d) = self { return d }
        return nil
    }

    public var stringValue: String? {
        if case .string(let s) = self { return copy s }
        return nil
    }
}

/// One `"key": value` pair of an object.
public struct Member: Equatable {
    public var key: String
    public var value: JSON

    public init(key: String, value: JSON) {
        self.key = key
        self.value = value
    }
}

/// Statistics over a document.
public struct Shape {
    public var nodes = 0
    public var depth = 0
    public var strings = 0
    public var numbers = 0
    public var longestKey = ""

    public init() {}
}

public func measure(_ value: borrowing JSON) -> Shape {
    var shape = Shape()
    walk(value, 1, &shape)
    return shape
}

private func walk(_ value: borrowing JSON, _ level: Int, _ shape: inout Shape) {
    shape.nodes += 1
    if level > shape.depth { shape.depth = level }
    switch value {
    case .string: shape.strings += 1
    case .number: shape.numbers += 1
    case .array(let items):
        for item in items {
            walk(item, level + 1, &shape)
        }
    case .object(let members):
        for m in members {
            if m.key.count > shape.longestKey.count { shape.longestKey = copy m.key }
            walk(m.value, level + 1, &shape)
        }
    default: break
    }
}
