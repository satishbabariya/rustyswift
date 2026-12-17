// A JSON encoder and decoder over a recursive enum: escaping, pretty printing with sorted keys,
// a character-level parser with error positions, path queries and a round trip.
// Ownership: functions borrow the tree; values reused after a call are passed as `copy` (valid Swift 5.9+).
indirect enum JSON: Equatable {
    case null
    case bool(Bool)
    case number(Int)
    case string(String)
    case array([JSON])
    case object([String: JSON])
}

enum JSONError: Error {
    case unexpected(Character, at: Int)
    case endOfInput
}

func escape(_ s: borrowing String) -> String {
    var out = "\""
    for ch in copy s {
        switch ch {
        case "\"": out += "\\\""
        case "\\": out += "\\\\"
        case "\n": out += "\\n"
        case "\t": out += "\\t"
        default: out.append(ch)
        }
    }
    return out + "\""
}

func encode(_ j: borrowing JSON) -> String {
    switch j {
    case .null: return "null"
    case .bool(let b): return b ? "true" : "false"
    case .number(let n): return String(n)
    case .string(let s): return escape(s)
    case .array(let items): return "[" + items.map { encode($0) }.joined(separator: ",") + "]"
    case .object(let fields):
        let parts = fields.keys.sorted().map { escape($0) + ":" + encode(fields[$0]!) }
        return "{" + parts.joined(separator: ",") + "}"
    }
}

func pretty(_ j: borrowing JSON, _ indent: Int = 0) -> String {
    let pad = String(repeating: "  ", count: indent + 1)
    let close = String(repeating: "  ", count: indent)
    switch j {
    case .array(let items) where !items.isEmpty:
        let inner = items.map { pad + pretty($0, indent + 1) }
        return "[\n" + inner.joined(separator: ",\n") + "\n" + close + "]"
    case .object(let fields) where !fields.isEmpty:
        let inner = fields.keys.sorted().map { pad + escape($0) + ": " + pretty(fields[$0]!, indent + 1) }
        return "{\n" + inner.joined(separator: ",\n") + "\n" + close + "}"
    default:
        return encode(j)
    }
}

struct Decoder {
    let chars: [Character]
    var pos = 0

    init(_ text: String) {
        chars = Array(text)
    }

    mutating func skipSpace() {
        while pos < chars.count && chars[pos].isWhitespace {
            pos += 1
        }
    }

    mutating func next() throws -> Character {
        guard pos < chars.count else { throw JSONError.endOfInput }
        let c = chars[pos]
        pos += 1
        return c
    }

    mutating func expect(_ word: String) throws {
        for w in word {
            let c = try next()
            if c != w {
                throw JSONError.unexpected(c, at: pos - 1)
            }
        }
    }

    mutating func value() throws -> JSON {
        skipSpace()
        guard pos < chars.count else { throw JSONError.endOfInput }
        let c = chars[pos]
        switch c {
        case "n": try expect("null"); return .null
        case "t": try expect("true"); return .bool(true)
        case "f": try expect("false"); return .bool(false)
        case "\"": return .string(try string())
        case "[":
            pos += 1
            var items: [JSON] = []
            skipSpace()
            if pos < chars.count && chars[pos] == "]" {
                pos += 1
                return .array(items)
            }
            while true {
                items.append(try value())
                skipSpace()
                let sep = try next()
                if sep == "]" { return .array(items) }
                if sep != "," { throw JSONError.unexpected(sep, at: pos - 1) }
            }
        case "{":
            pos += 1
            var fields: [String: JSON] = [:]
            skipSpace()
            if pos < chars.count && chars[pos] == "}" {
                pos += 1
                return .object(fields)
            }
            while true {
                skipSpace()
                let key = try string()
                skipSpace()
                try expect(":")
                fields[key] = try value()
                skipSpace()
                let sep = try next()
                if sep == "}" { return .object(fields) }
                if sep != "," { throw JSONError.unexpected(sep, at: pos - 1) }
            }
        default:
            var sign = 1
            if c == "-" {
                sign = -1
                pos += 1
            }
            var n = 0
            var digits = 0
            while pos < chars.count, let d = chars[pos].wholeNumberValue {
                n = n * 10 + d
                pos += 1
                digits += 1
            }
            if digits == 0 { throw JSONError.unexpected(c, at: pos) }
            return .number(sign * n)
        }
    }

    mutating func string() throws -> String {
        try expect("\"")
        var out = ""
        while true {
            let c = try next()
            if c == "\"" { return out }
            if c == "\\" {
                let e = try next()
                switch e {
                case "n": out.append("\n")
                case "t": out.append("\t")
                default: out.append(e)
                }
            } else {
                out.append(c)
            }
        }
    }
}

func query(_ j: borrowing JSON, _ path: [String]) -> JSON? {
    var cur = copy j
    for step in path {
        switch cur {
        case .object(let fields):
            guard let next = fields[step] else { return nil }
            cur = next
        case .array(let items):
            guard let i = Int(step), i >= 0, i < items.count else { return nil }
            cur = items[i]
        default:
            return nil
        }
    }
    return cur
}

let doc = JSON.object([
    "name": .string("rustyswift \"core\""),
    "version": .number(2),
    "tags": .array([.string("swift"), .string("rust"), .null]),
    "meta": .object(["stable": .bool(false), "lines": .number(-1200), "empty": .array([])]),
])
let text = encode(doc)
print(text)
print(pretty(doc))
var d = Decoder(copy text)
let back = try! d.value()
print(back == doc, encode(back) == text)
print(encode(query(doc, ["meta", "lines"])!), encode(query(doc, ["tags", "1"])!), query(doc, ["tags", "7"]) == nil)
let inputs = ["[1, 2,  {\"a\": [true, null]} ]", "{\"k\": \"tab\\tand\\\\slash\"}", "[1 2]", "{\"x\": tru}", "[", "-", "  {}  "]
for input in inputs {
    var p = Decoder(input)
    do {
        let v = try p.value()
        print("ok", encode(v))
    } catch JSONError.unexpected(let c, let at) {
        print("unexpected '\(c)' at \(at)")
    } catch {
        print("error:", error)
    }
}
