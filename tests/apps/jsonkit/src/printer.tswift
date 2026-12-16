/// Text for a number: integral values print without a fraction, like JavaScript.
func numberText(_ d: Double) -> String {
    if d == d.rounded() && abs(d) < 1e15 {
        return String(Int(d))
    }
    return "\(d)"
}

func quoted(_ s: borrowing String) -> String {
    var out = "\""
    for c in borrow s {
        switch c {
        case "\"": out += "\\\""
        case "\\": out += "\\\\"
        case "\n": out += "\\n"
        case "\t": out += "\\t"
        default: out.append(c)
        }
    }
    out += "\""
    return out
}

/// The document on one line, with no spaces.
public func compact(_ value: borrowing JSON) -> String {
    switch value {
    case .null: return "null"
    case .bool(let b): return b ? "true" : "false"
    case .number(let d): return numberText(d)
    case .string(let s): return quoted(s)
    case .array(let items):
        return "[" + items.map { compact($0) }.joined(separator: ",") + "]"
    case .object(let members):
        return "{" + members.map { quoted($0.key) + ":" + compact($0.value) }.joined(separator: ",") + "}"
    }
}

/// Indented output. Arrays of scalars that fit in `width` stay on one line.
public struct PrettyPrinter {
    public var indent: Int
    public var width: Int
    public var sortKeys: Bool

    public init(indent: Int = 2, width: Int = 60, sortKeys: Bool = false) {
        self.indent = indent
        self.width = width
        self.sortKeys = sortKeys
    }

    public func print(_ value: borrowing JSON) -> String {
        var out = ""
        write(value, 0, &out)
        return out
    }

    func pad(_ level: Int) -> String {
        String(repeating: " ", count: level * indent)
    }

    func write(_ value: borrowing JSON, _ level: Int, _ out: inout String) {
        switch value {
        case .array(let items):
            if items.isEmpty {
                out += "[]"
                return
            }
            let flat = compact(value)
            if items.allSatisfy({ $0.isScalar }) && flat.count + level * indent <= width {
                out += items.map { compact($0) }.joined(separator: ", ").wrapped("[", "]")
                return
            }
            out += "[\n"
            for (i, item) in items.enumerated() {
                out += pad(level + 1)
                write(item, level + 1, &out)
                out += i == items.count - 1 ? "\n" : ",\n"
            }
            out += pad(level) + "]"
        case .object(let members):
            if members.isEmpty {
                out += "{}"
                return
            }
            var ordered = copy members
            if sortKeys {
                ordered.sort { $0.key < $1.key }
            }
            out += "{\n"
            for (i, m) in ordered.enumerated() {
                out += pad(level + 1) + quoted(m.key) + ": "
                write(m.value, level + 1, &out)
                out += i == ordered.count - 1 ? "\n" : ",\n"
            }
            out += pad(level) + "}"
        default:
            out += compact(value)
        }
    }
}

extension String {
    func wrapped(_ open: String, _ close: String) -> String {
        open + self + close
    }
}
