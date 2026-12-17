// A JSON-like value type with a pretty printer.
indirect enum JSON {
    case null
    case bool(Bool)
    case number(Double)
    case string(String)
    case array([JSON])
    case object([(String, JSON)])
}

func render(_ j: JSON, indent: Int = 0) -> String {
    let pad = String(repeating: "  ", count: indent)
    let inner = String(repeating: "  ", count: indent + 1)
    switch j {
    case .null:
        return "null"
    case .bool(let b):
        return b ? "true" : "false"
    case .number(let n):
        if n == n.rounded() && abs(n) < 1e15 {
            return String(Int(n))
        }
        return String(n)
    case .string(let s):
        return "\"\(s)\""
    case .array(let items):
        if items.isEmpty { return "[]" }
        let parts = items.map { inner + render($0, indent: indent + 1) }
        return "[\n" + parts.joined(separator: ",\n") + "\n" + pad + "]"
    case .object(let fields):
        if fields.isEmpty { return "{}" }
        let parts = fields.map { field in inner + "\"\(field.0)\": " + render(field.1, indent: indent + 1) }
        return "{\n" + parts.joined(separator: ",\n") + "\n" + pad + "}"
    }
}

func depth(_ j: JSON) -> Int {
    switch j {
    case .array(let xs): return 1 + (xs.map { depth($0) }.max() ?? 0)
    case .object(let fs): return 1 + (fs.map { depth($0.1) }.max() ?? 0)
    default: return 0
    }
}

// Ownership: Swift copies here; rustyswift moves, so the program says `copy` (valid Swift 5.9+ on locals).
func run() {
    let doc = JSON.object([
        ("name", .string("rustyswift")),
        ("version", .number(0.1)),
        ("stars", .number(42)),
        ("tags", .array([.string("swift"), .string("rust")])),
        ("license", .null),
        ("meta", .object([("stable", .bool(false)), ("deps", .array([]))])),
    ])
    print(render(copy doc))
    print(depth(doc))
}

run()
