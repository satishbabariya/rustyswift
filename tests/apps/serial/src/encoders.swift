/// A format that writes a `Node` tree.
protocol Encoder {
    var name: String { get }
    func encode(_ node: Node) -> String
}

extension Encoder {
    /// Any serializable value, through its `Node`.
    func encode<T: Serializable>(value: T) -> String { encode(value.serialized()) }
    func encodeAll<S: Sequence>(_ values: S) -> [String] where S.Element: Serializable {
        values.map { encode(value: $0) }
    }
}

struct JSONEncoder: Encoder {
    var name: String { "json" }
    func encode(_ node: Node) -> String {
        switch node {
        case .null: return "null"
        case let .bool(b): return b ? "true" : "false"
        case let .int(n): return String(n)
        case let .double(d): return String(d)
        case let .string(s): return quote(s)
        case let .array(xs): return "[" + xs.map(encode).joined(separator: ",") + "]"
        case let .object(fs): return "{" + fs.map { quote($0.0) + ":" + encode($0.1) }.joined(separator: ",") + "}"
        }
    }
    private func quote(_ s: String) -> String {
        var out = "\""
        for c in s {
            switch c {
            case "\"": out += "\\\""
            case "\\": out += "\\\\"
            case "\n": out += "\\n"
            default: out.append(c)
            }
        }
        return out + "\""
    }
}

/// An indented, YAML-like outline.
struct OutlineEncoder: Encoder {
    var indent = 2
    var name: String { "outline" }
    func encode(_ node: Node) -> String {
        lines(node, depth: 0).joined(separator: "\n")
    }
    private func lines(_ node: Node, depth: Int) -> [String] {
        let pad = String(repeating: " ", count: depth * indent)
        switch node {
        case let .array(xs):
            return xs.flatMap { x -> [String] in
                let inner = lines(x, depth: depth + 1)
                return ["\(pad)-"] + inner
            }
        case let .object(fs):
            return fs.flatMap { f -> [String] in
                switch f.1 {
                case .array, .object: return ["\(pad)\(f.0):"] + lines(f.1, depth: depth + 1)
                default: return ["\(pad)\(f.0): \(JSONEncoder().encode(f.1))"]
                }
            }
        default:
            return [pad + JSONEncoder().encode(node)]
        }
    }
}

/// Counts what it would write, by kind.
final class StatsEncoder: Encoder {
    private(set) var counts: [String: Int] = [:]
    var name: String { "stats" }
    func encode(_ node: Node) -> String {
        visit(node)
        return counts.keys.sorted().map { "\($0)=\(counts[$0]!)" }.joined(separator: " ")
    }
    private func visit(_ node: Node) {
        let kind: String
        switch node {
        case .null: kind = "null"
        case .bool: kind = "bool"
        case .int: kind = "int"
        case .double: kind = "double"
        case .string: kind = "string"
        case let .array(xs):
            kind = "array"
            xs.forEach(visit)
        case let .object(fs):
            kind = "object"
            fs.forEach { visit($0.1) }
        }
        counts[kind, default: 0] += 1
    }
}
