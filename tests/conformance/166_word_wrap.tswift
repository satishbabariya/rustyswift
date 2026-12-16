// Word wrapping: greedy line filling to a width, centering each line with padding, words per
// line, a word longer than the width on its own line, and edge cases (empty text, width 1).
func wrap(_ text: String, width: Int) -> [String] {
    var lines: [String] = []
    var current = ""
    for word in text.split(separator: " ") {
        let w = String(word)
        if current.isEmpty {
            current = w
        } else if current.count + 1 + w.count <= width {
            current += " " + w
        } else {
            lines.append(current)
            current = w
        }
    }
    if !current.isEmpty {
        lines.append(current)
    }
    return lines
}

func center(_ s: String, _ width: Int) -> String {
    let total = max(0, width - s.count)
    let left = total / 2
    return String(repeating: " ", count: left) + s + String(repeating: " ", count: total - left)
}

let text = "the quick brown fox jumps over the extraordinarily lazy dog"
let lines = wrap(text, width: 14)
for l in copy lines {
    print("|" + center(l, 16) + "|")
}
print(lines.map { $0.split(separator: " ").count })
print(wrap("", width: 5), wrap("a b c", width: 1))
