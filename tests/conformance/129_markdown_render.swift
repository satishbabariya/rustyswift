// Ownership: values used again after being stored are passed as `copy` (valid Swift 5.9+).
// A markdown-to-text renderer: block parsing into an enum (headings, paragraphs, lists,
// quotes, code blocks, rules), inline formatting over characters (bold, italic, code, links),
// heading underlines measured in characters, and word wrapping of paragraphs.
enum Block {
    case heading(level: Int, text: String)
    case paragraph(String)
    case bullet([String])
    case numbered([String])
    case quote(String)
    case code([String])
    case rule
}

func parseBlocks(_ src: String) -> [Block] {
    var blocks: [Block] = []
    var para: [String] = []
    var list: [String] = []
    var listOrdered = false
    var code: [String] = []
    var inCode = false

    func flushPara(_ blocks: inout [Block], _ para: inout [String]) {
        if !para.isEmpty {
            blocks.append(.paragraph(para.joined(separator: " ")))
            para = []
        }
    }
    func flushList(_ blocks: inout [Block], _ list: inout [String], _ ordered: Bool) {
        if !list.isEmpty {
            blocks.append(ordered ? .numbered(copy list) : .bullet(copy list))
            list = []
        }
    }

    for raw in src.split(separator: "\n", omittingEmptySubsequences: false) {
        let line = String(raw)
        if line.hasPrefix("```") {
            if inCode {
                blocks.append(.code(code))
                code = []
            } else {
                flushPara(&blocks, &para)
                flushList(&blocks, &list, listOrdered)
            }
            inCode.toggle()
            continue
        }
        if inCode {
            code.append(line)
            continue
        }
        let trimmed = line.drop(while: { $0 == " " })
        if trimmed.isEmpty {
            flushPara(&blocks, &para)
            flushList(&blocks, &list, listOrdered)
        } else if trimmed.hasPrefix("#") {
            flushPara(&blocks, &para)
            let level = trimmed.prefix(while: { $0 == "#" }).count
            blocks.append(.heading(level: level, text: String(trimmed.dropFirst(level).drop(while: { $0 == " " }))))
        } else if trimmed == "---" {
            flushPara(&blocks, &para)
            blocks.append(.rule)
        } else if trimmed.hasPrefix("- ") || trimmed.hasPrefix("* ") {
            flushPara(&blocks, &para)
            listOrdered = false
            list.append(String(trimmed.dropFirst(2)))
        } else if let dot = trimmed.firstIndex(of: "."), !trimmed[..<dot].isEmpty, trimmed[..<dot].allSatisfy({ $0.isNumber }) {
            flushPara(&blocks, &para)
            listOrdered = true
            list.append(String(trimmed[trimmed.index(after: dot)...].drop(while: { $0 == " " })))
        } else if trimmed.hasPrefix(">") {
            flushPara(&blocks, &para)
            blocks.append(.quote(String(trimmed.dropFirst().drop(while: { $0 == " " }))))
        } else {
            para.append(String(trimmed))
        }
    }
    flushPara(&blocks, &para)
    flushList(&blocks, &list, listOrdered)
    return blocks
}

func inline(_ text: String) -> String {
    let chars = Array(text)
    var out = ""
    var i = 0
    while i < chars.count {
        let c = chars[i]
        if c == "*" && i + 1 < chars.count && chars[i + 1] == "*" {
            var j = i + 2
            var inner = ""
            while j + 1 < chars.count && !(chars[j] == "*" && chars[j + 1] == "*") {
                inner.append(chars[j])
                j += 1
            }
            out += inner.uppercased()
            i = j + 2
        } else if c == "*" || c == "`" {
            var j = i + 1
            var inner = ""
            while j < chars.count && chars[j] != c {
                inner.append(chars[j])
                j += 1
            }
            out += c == "*" ? "_\(inner)_" : "'\(inner)'"
            i = j + 1
        } else if c == "[", let close = chars[i...].firstIndex(of: "]"), close + 1 < chars.count, chars[close + 1] == "(",
                  let end = chars[close...].firstIndex(of: ")") {
            let label = String(chars[(i + 1)..<close])
            let url = String(chars[(close + 2)..<end])
            out += "\(label) <\(url)>"
            i = end + 1
        } else {
            out.append(c)
            i += 1
        }
    }
    return out
}

func wrap(_ text: String, _ width: Int, indent: String = "") -> [String] {
    var lines: [String] = []
    var cur = copy indent
    for word in text.split(separator: " ") {
        if cur.count > indent.count && cur.count + 1 + word.count > width {
            lines.append(cur)
            cur = copy indent
        }
        cur += (cur.count > indent.count ? " " : "") + word
    }
    lines.append(cur)
    return lines
}

func render(_ blocks: [Block], width: Int) -> String {
    var out: [String] = []
    for block in blocks {
        switch block {
        case .heading(let level, let text):
            let t = inline(text)
            out.append(level == 1 ? t.uppercased() : copy t)
            out.append(String(repeating: level == 1 ? "=" : "-", count: t.count))
        case .paragraph(let text):
            out += wrap(inline(text), width)
        case .bullet(let items):
            for item in items {
                out.append("  • " + inline(item))
            }
        case .numbered(let items):
            for (n, item) in items.enumerated() {
                out.append("  \(n + 1)) " + inline(item))
            }
        case .quote(let text):
            out += wrap(inline(text), width, indent: "  | ")
        case .code(let lines):
            out += lines.map { "    " + $0 }
        case .rule:
            out.append(String(repeating: "~", count: width))
        }
        out.append("")
    }
    return out.joined(separator: "\n")
}

let doc = """
# Café **menu**

Welcome to the *best* café in town. Our coffee is roasted daily and served with `care`; see [our site](https://cafe.example) for hours.

## Drinks
- Espresso **double**
- Crème brûlée latte
* Tea

1. Order at the counter
2. Pay with `card`
10. Enjoy

> Coffee is a language in itself. Drink it slowly and often.

```
let price = 3.50
print(price)
```
---
Thanks!
"""
let blocks = parseBlocks(doc)
print(blocks.count)
print(render(blocks, width: 32))
