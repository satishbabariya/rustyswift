enum JSON: CustomStringConvertible, Equatable {
    case null, bool(Bool), number(Double), string(String), array([JSON]), object([(String, JSON)])
    static func == (a: JSON, b: JSON) -> Bool { a.description == b.description }
    var description: String {
        switch self {
        case .null: return "null"
        case .bool(let b): return b ? "true" : "false"
        case .number(let n): return n == n.rounded() && abs(n) < 1e15 ? String(Int(n)) : String(n)
        case .string(let s): return "\"" + s + "\""
        case .array(let xs): return "[" + xs.map(\.description).joined(separator: ",") + "]"
        case .object(let kv): return "{" + kv.map { "\"\($0.0)\":\($0.1)" }.joined(separator: ",") + "}"
        }
    }
    subscript(key: String) -> JSON? {
        guard case .object(let kv) = self else { return nil }
        return kv.first { $0.0 == key }?.1
    }
}
struct JSONParser {
    let chars: [Character]
    var i = 0
    init(_ s: String) { chars = Array(s) }
    enum Err: Error { case unexpected(Character?, Int) }
    mutating func skipWS() { while i < chars.count, chars[i].isWhitespace { i += 1 } }
    mutating func parse() throws -> JSON {
        skipWS()
        guard i < chars.count else { throw Err.unexpected(nil, i) }
        switch chars[i] {
        case "n": i += 4; return .null
        case "t": i += 4; return .bool(true)
        case "f": i += 5; return .bool(false)
        case "\"": return .string(try parseString())
        case "[":
            i += 1; var xs: [JSON] = []
            skipWS()
            if chars[i] == "]" { i += 1; return .array(xs) }
            while true {
                xs.append(try parse()); skipWS()
                if chars[i] == "," { i += 1; continue }
                if chars[i] == "]" { i += 1; return .array(xs) }
                throw Err.unexpected(chars[i], i)
            }
        case "{":
            i += 1; var kv: [(String, JSON)] = []
            skipWS()
            if chars[i] == "}" { i += 1; return .object(kv) }
            while true {
                skipWS(); let k = try parseString(); skipWS()
                guard chars[i] == ":" else { throw Err.unexpected(chars[i], i) }
                i += 1
                kv.append((k, try parse())); skipWS()
                if chars[i] == "," { i += 1; continue }
                if chars[i] == "}" { i += 1; return .object(kv) }
                throw Err.unexpected(chars[i], i)
            }
        default:
            var s = ""
            while i < chars.count, chars[i].isNumber || "-+.eE".contains(chars[i]) { s.append(chars[i]); i += 1 }
            guard let d = Double(s) else { throw Err.unexpected(chars[i], i) }
            return .number(d)
        }
    }
    mutating func parseString() throws -> String {
        i += 1; var s = ""
        while i < chars.count, chars[i] != "\"" {
            if chars[i] == "\\" { i += 1; s.append(chars[i] == "n" ? "\n" : chars[i]) } else { s.append(chars[i]) }
            i += 1
        }
        i += 1
        return s
    }
}
var p = JSONParser(#"{"name": "rusty", "tags": ["a", "b"], "n": 3, "pi": 3.5, "ok": true, "none": null}"#)
do {
    let j = try p.parse()
    print(j)
    print(j["tags"] ?? .null, j["n"]!, j["missing"] == nil)
    if case .array(let tags)? = j["tags"] { print(tags.count) }
} catch { print("error", error) }
var bad = JSONParser("[1, 2 x")
do { _ = try bad.parse() } catch JSONParser.Err.unexpected(let c, let at) { print("unexpected", c.map(String.init) ?? "eof", at) } catch { print(error) }
