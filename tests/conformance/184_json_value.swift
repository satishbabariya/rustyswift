// A JSON-like value as an indirect enum: nested arrays and objects, rendering to compact text
// with escaped strings and sorted object keys, depth by recursion, and path lookup.
// Ownership: a lookup that ends at the value itself returns `copy self` (valid Swift 5.9+).
indirect enum Value {
    case null
    case bool(Bool)
    case number(Int)
    case string(String)
    case array([Value])
    case object([String: Value])

    func render() -> String {
        switch self {
        case .null:
            return "null"
        case .bool(let b):
            return b ? "true" : "false"
        case .number(let n):
            return String(n)
        case .string(let s):
            var out = "\""
            for c in s {
                if c == "\"" {
                    out += "\\\""
                } else if c == "\n" {
                    out += "\\n"
                } else {
                    out.append(c)
                }
            }
            return out + "\""
        case .array(let xs):
            return "[" + xs.map { $0.render() }.joined(separator: ",") + "]"
        case .object(let d):
            return "{" + d.keys.sorted().map { "\"\($0)\":" + d[$0]!.render() }.joined(separator: ",") + "}"
        }
    }

    var depth: Int {
        switch self {
        case .array(let xs): return 1 + (xs.map { $0.depth }.max() ?? 0)
        case .object(let d): return 1 + (d.values.map { $0.depth }.max() ?? 0)
        default: return 0
        }
    }

    func lookup(_ path: [String]) -> Value? {
        guard let first = path.first else {
            return copy self
        }
        switch self {
        case .object(let d):
            return d[first]?.lookup(Array(path.dropFirst()))
        case .array(let xs):
            guard let i = Int(first), i >= 0, i < xs.count else {
                return nil
            }
            return xs[i].lookup(Array(path.dropFirst()))
        default:
            return nil
        }
    }
}

let doc = Value.object([
    "name": .string("rustyswift \"core\""),
    "tags": .array([.string("rust"), .string("swift")]),
    "meta": .object(["stars": .number(42), "draft": .bool(false), "parent": .null]),
])
print(doc.render())
print(doc.depth, Value.number(1).depth, Value.array([]).depth)
print(doc.lookup(["meta", "stars"])?.render() ?? "missing")
print(doc.lookup(["tags", "1"])?.render() ?? "missing", doc.lookup(["tags", "9"])?.render() ?? "missing")
print(Value.string("a\nb").render())
