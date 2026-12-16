/// Escapes the characters HTML gives meaning to.
func escape(_ s: borrowing String) -> String {
    var out = ""
    for c in borrow s {
        switch c {
        case "<": out += "&lt;"
        case ">": out += "&gt;"
        case "&": out += "&amp;"
        case "\"": out += "&quot;"
        default: out.append(c)
        }
    }
    return out
}

/// Inline markup: `code`, **strong**, *emphasis*, [links](url), ![images](src), and
/// backslash escapes. Unclosed markers are kept as text.
struct InlineRenderer {
    private let chars: [Character]
    private var i = 0

    init(_ text: borrowing String) {
        chars = Array(text)
    }

    static func render(_ text: borrowing String) -> String {
        var r = InlineRenderer(text)
        return r.run(until: nil)
    }

    private func find(_ needle: borrowing String, from: Int) -> Int? {
        let n = Array(needle)
        var j = from
        while j + n.count <= chars.count {
            // an escaped character never closes anything
            if chars[j] == "\\" && n[0] != "\\" {
                j += 2
                continue
            }
            if Array(chars[j..<(j + n.count)]) == n { return j }
            j += 1
        }
        return nil
    }

    private mutating func run(until stop: String?) -> String {
        var out = ""
        while i < chars.count {
            if let s = borrow stop, find(s, from: i) == i { return out }
            let c = chars[i]
            switch c {
            case "\\" where i + 1 < chars.count:
                out += escape(String(chars[i + 1]))
                i += 2
            case "`":
                if let close = find("`", from: i + 1) {
                    out += "<code>" + escape(String(chars[(i + 1)..<close])) + "</code>"
                    i = close + 1
                } else {
                    out += "`"
                    i += 1
                }
            case "*":
                let strong = i + 1 < chars.count && chars[i + 1] == "*"
                let marker = strong ? "**" : "*"
                // an opening marker must be followed by text, not a space
                let opens = i + marker.count < chars.count && chars[i + marker.count] != " "
                if opens, let close = find(marker, from: i + marker.count), close > i + marker.count {
                    var inner = InlineRenderer(String(chars[(i + marker.count)..<close]))
                    let body = inner.run(until: nil)
                    out += strong ? "<strong>\(body)</strong>" : "<em>\(body)</em>"
                    i = close + marker.count
                } else {
                    out += escape(marker)
                    i += marker.count
                }
            case "!" where i + 1 < chars.count && chars[i + 1] == "[":
                if let (label, url, end) = link(at: i + 1) {
                    out += "<img src=\"\(escape(url))\" alt=\"\(escape(label))\">"
                    i = end
                } else {
                    out += "!"
                    i += 1
                }
            case "[":
                if let (label, url, end) = link(at: i) {
                    out += "<a href=\"\(escape(url))\">" + InlineRenderer.render(label) + "</a>"
                    i = end
                } else {
                    out += "["
                    i += 1
                }
            default:
                out += escape(String(c))
                i += 1
            }
        }
        return out
    }

    /// `[label](url)` starting at `at`: the label, the url and the index after `)`.
    private func link(at: Int) -> (String, String, Int)? {
        guard let close = find("](", from: at + 1), let end = find(")", from: close + 2) else { return nil }
        return (String(chars[(at + 1)..<close]), String(chars[(close + 2)..<end]), end + 1)
    }
}
