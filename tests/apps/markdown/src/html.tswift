/// A heading's anchor: lowercase letters and digits, words joined by `-`.
func slug(_ text: borrowing String) -> String {
    var out = ""
    var dash = false
    for c in text.lowercased() {
        if c.isLetter || c.isNumber {
            if dash && !out.isEmpty { out += "-" }
            out.append(c)
            dash = false
        } else {
            dash = true
        }
    }
    return out
}

final class HTMLWriter {
    private var lines: [String] = []
    private var depth = 0
    private(set) var headings: [(Int, String, String)] = []
    private var slugCounts: [String: Int] = [:]

    func line(_ s: String) {
        lines.append(String(repeating: "  ", count: depth) + s)
    }

    func open(_ tag: borrowing String) {
        line("<\(tag)>")
        depth += 1
    }

    func close(_ tag: borrowing String) {
        depth -= 1
        line("</\(tag)>")
    }

    func uniqueSlug(_ text: borrowing String) -> String {
        let base = slug(text)
        let n = slugCounts[base, default: 0]
        slugCounts[base] = n + 1
        return n == 0 ? base : "\(base)-\(n)"
    }

    func write(all blocks: borrowing [Block]) {
        for b in borrow blocks { write(b) }
    }

    func write(_ b: borrowing Block) {
        switch b {
        case .heading(let level, let text):
            let id = uniqueSlug(text)
            headings.append((level, copy text, copy id))
            line("<h\(level) id=\"\(id)\">" + InlineRenderer.render(text) + "</h\(level)>")
        case .paragraph(let text):
            line("<p>" + InlineRenderer.render(text) + "</p>")
        case .code(let language, let body):
            let cls = language.isEmpty ? "" : " class=\"language-\(language)\""
            var text = "<pre><code\(cls)>"
            text += body.map { escape($0) }.joined(separator: "\n")
            line(text + "</code></pre>")
        case .quote(let inner):
            open("blockquote")
            write(all: inner)
            close("blockquote")
        case .list(let ordered, let items):
            let tag = ordered ? "ol" : "ul"
            open(tag)
            for item in items {
                // a single paragraph is written inline, as a "tight" list
                if item.count == 1, case .paragraph(let text) = item[0] {
                    line("<li>" + InlineRenderer.render(text) + "</li>")
                } else {
                    open("li")
                    write(all: item)
                    close("li")
                }
            }
            close(tag)
        case .rule:
            line("<hr>")
        }
    }

    var html: String { lines.joined(separator: "\n") }

    /// A nested list of links to the headings, from level 2 down.
    func tableOfContents() -> String {
        var out: [String] = []
        for (level, text, id) in borrow headings where level >= 2 {
            out.append(String(repeating: "  ", count: level - 2) + "- [\(text)](#\(id))")
        }
        return out.joined(separator: "\n")
    }
}
