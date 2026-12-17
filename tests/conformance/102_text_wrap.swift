// Greedy word wrapping, right alignment and centering with padding, a boxed table, counting
// columns in characters (graphemes), not bytes.
func wrap(_ text: String, width: Int) -> [String] {
    var lines: [String] = []
    var current = ""
    for word in text.split(separator: " ") {
        if current.isEmpty {
            current = String(word)
        } else if current.count + 1 + word.count <= width {
            current += " " + word
        } else {
            lines.append(current)
            current = String(word)
        }
    }
    if !current.isEmpty {
        lines.append(current)
    }
    return lines
}

func pad(_ s: String, _ width: Int, align: String) -> String {
    let gap = max(0, width - s.count)
    switch align {
    case "right":
        return String(repeating: " ", count: gap) + s
    case "center":
        let left = gap / 2
        return String(repeating: " ", count: left) + s + String(repeating: " ", count: gap - left)
    default:
        return s + String(repeating: " ", count: gap)
    }
}

let text = "Swift syntax with Rust semantics: moves are explicit, copies are visible, and the borrow checker is everywhere."
for line in wrap(text, width: 24) {
    print("|" + pad(line, 24, align: "left") + "|")
}
print("")
for line in wrap("naïve café résumé über façade", width: 12) {
    print("[" + pad(line, 12, align: "right") + "]")
}
let rows = [("item", "qty"), ("crème", "2"), ("🍎", "10"), ("tea", "100")]
let w0 = rows.map { $0.0.count }.max()!
let w1 = rows.map { $0.1.count }.max()!
let border = "+" + String(repeating: "-", count: w0 + 2) + "+" + String(repeating: "-", count: w1 + 2) + "+"
print(border)
for (i, r) in rows.enumerated() {
    print("| " + pad(r.0, w0, align: "center") + " | " + pad(r.1, w1, align: "right") + " |")
    if i == 0 {
        print(border)
    }
}
print(border)
print(wrap("supercalifragilistic is long", width: 5))
