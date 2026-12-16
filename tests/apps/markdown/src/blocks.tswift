indirect enum Block {
    case heading(level: Int, text: String)
    case paragraph(String)
    case code(language: String, lines: [String])
    case quote([Block])
    case list(ordered: Bool, items: [[Block]])
    case rule
}

/// Line-oriented block parser.
struct BlockParser {
    private let lines: [String]
    private var i = 0

    init(_ text: borrowing String) {
        lines = text.split(separator: "\n", omittingEmptySubsequences: false).map { String($0) }
    }

    init(lines: [String]) {
        self.lines = lines
    }

    mutating func parse() -> [Block] {
        var out: [Block] = []
        while i < lines.count {
            if let b = block() { out.append(b) }
        }
        return out
    }

    private func isBlank(_ s: borrowing String) -> Bool {
        s.allSatisfy { $0 == " " }
    }

    private func headingLevel(_ s: borrowing String) -> Int? {
        var n = 0
        for c in borrow s {
            if c == "#" { n += 1 } else { break }
        }
        if n >= 1 && n <= 6 && s.count > n && Array(s)[n] == " " { return n }
        return nil
    }

    private func isRule(_ s: borrowing String) -> Bool {
        let t = s.filter { $0 != " " }
        return t.count >= 3 && (t.allSatisfy { $0 == "-" } || t.allSatisfy { $0 == "*" })
    }

    /// The marker length of a list item (`- `, `* `, `12. `), and whether it is ordered.
    private func listMarker(_ s: borrowing String) -> (Int, Bool)? {
        if s.hasPrefix("- ") || s.hasPrefix("* ") { return (2, false) }
        var digits = 0
        for c in borrow s {
            if c.isNumber { digits += 1 } else { break }
        }
        if digits > 0 && s.dropFirst(digits).hasPrefix(". ") { return (digits + 2, true) }
        return nil
    }

    private mutating func block() -> Block? {
        let line = lines[i]
        if isBlank(line) {
            i += 1
            return nil
        }
        if let level = headingLevel(line) {
            i += 1
            return .heading(level: level, text: String(line.dropFirst(level + 1)))
        }
        if line.hasPrefix("```") {
            let lang = String(line.dropFirst(3))
            var body: [String] = []
            i += 1
            while i < lines.count && !lines[i].hasPrefix("```") {
                body.append(lines[i])
                i += 1
            }
            i += 1
            return .code(language: lang, lines: body)
        }
        if isRule(line) {
            i += 1
            return .rule
        }
        if line.hasPrefix(">") {
            var inner: [String] = []
            while i < lines.count && lines[i].hasPrefix(">") {
                let l = String(lines[i].dropFirst())
                inner.append(l.hasPrefix(" ") ? String(l.dropFirst()) : l)
                i += 1
            }
            var sub = BlockParser(lines: inner)
            return .quote(sub.parse())
        }
        if let (width, ordered) = listMarker(line) {
            return list(ordered: ordered, firstWidth: width)
        }
        // a paragraph runs to a blank line or another block's start
        var text = line
        i += 1
        while i < lines.count {
            let l = lines[i]
            if isBlank(l) || headingLevel(l) != nil || l.hasPrefix("```") || l.hasPrefix(">") || listMarker(l) != nil || isRule(l) { break }
            text += " " + l
            i += 1
        }
        return .paragraph(text)
    }

    private mutating func list(ordered: Bool, firstWidth: Int) -> Block {
        var items: [[Block]] = []
        var width = firstWidth
        while i < lines.count {
            guard let (w, o) = listMarker(lines[i]), o == ordered else { break }
            width = w
            var body = [String(lines[i].dropFirst(width))]
            i += 1
            // continuation lines are indented by at least two spaces
            while i < lines.count && lines[i].hasPrefix("  ") {
                body.append(String(lines[i].dropFirst(width <= 2 ? 2 : min(width, 3))))
                i += 1
            }
            var sub = BlockParser(lines: body)
            items.append(sub.parse())
        }
        return .list(ordered: ordered, items: items)
    }
}
