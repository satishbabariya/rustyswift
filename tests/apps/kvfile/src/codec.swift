/// The file format: one `key=value` line per entry, in key order. `\`, `=` and newlines in a key
/// or value are escaped (`\\`, `\e`, `\n`), so every line splits at its one bare `=`.
enum Codec {
    static func escape(_ s: String) -> String {
        var out = ""
        for c in s {
            switch c {
            case "\\": out += "\\\\"
            case "=": out += "\\e"
            case "\n": out += "\\n"
            default: out.append(c)
            }
        }
        return out
    }

    static func unescape(_ s: String, line: Int) throws(StoreError) -> String {
        var out = ""
        var pending = false
        for c in s {
            if pending {
                switch c {
                case "\\": out += "\\"
                case "e": out += "="
                case "n": out += "\n"
                default: throw StoreError.corrupt(line: line, reason: "unknown escape \\\(c)")
                }
                pending = false
            } else if c == "\\" {
                pending = true
            } else {
                out.append(c)
            }
        }
        if pending {
            throw StoreError.corrupt(line: line, reason: "dangling escape")
        }
        return out
    }

    static func encode(_ key: String, _ value: String) -> String {
        "\(escape(key))=\(escape(value))\n"
    }

    /// One line back into its key and value.
    static func decode(_ text: String, line: Int) throws(StoreError) -> (String, String) {
        let parts = text.split(separator: "=", omittingEmptySubsequences: false)
        guard parts.count == 2 else {
            throw StoreError.corrupt(line: line, reason: "expected one '=', found \(parts.count - 1)")
        }
        return (try unescape(String(parts[0]), line: line), try unescape(String(parts[1]), line: line))
    }
}
