/// Words of `text`: runs of letters, digits and apostrophes, lowercased.
func words(in text: String) -> [String] {
    var out: [String] = []
    var current = ""
    for ch in text {
        if ch.isLetter || ch.isNumber || (ch == "'" && !current.isEmpty) {
            current.append(ch)
        } else if !current.isEmpty {
            out.append(current.lowercased())
            current = ""
        }
    }
    if !current.isEmpty { out.append(current.lowercased()) }
    // a trailing apostrophe (`dogs'`) is not part of the word
    return out.map { $0.hasSuffix("'") ? String($0.dropLast()) : $0 }
}

struct Frequency {
    let word: String
    let count: Int
}

/// The `limit` most frequent words; ties go alphabetically.
func topWords(_ ws: [String], limit: Int, ignoring stop: Set<String> = []) -> [Frequency] {
    var counts: [String: Int] = [:]
    for w in ws where !stop.contains(w) {
        counts[w, default: 0] += 1
    }
    let sorted = counts.sorted { a, b in
        a.value != b.value ? a.value > b.value : a.key < b.key
    }
    return sorted.prefix(limit).map { Frequency(word: $0.key, count: $0.value) }
}

/// Greedy word wrap to `width` columns.
func wrap(_ text: String, width: Int) -> [String] {
    var lines: [String] = []
    var line = ""
    for word in text.split(separator: " ", omittingEmptySubsequences: true) {
        if line.isEmpty {
            line = String(word)
        } else if line.count + 1 + word.count <= width {
            line += " " + word
        } else {
            lines.append(line)
            line = String(word)
        }
    }
    if !line.isEmpty { lines.append(line) }
    return lines
}

/// Right-pads (or truncates with an ellipsis) to exactly `width` characters.
func fit(_ s: String, _ width: Int) -> String {
    if s.count > width {
        return String(s.prefix(width - 1)) + "…"
    }
    return s + String(repeating: " ", count: width - s.count)
}

/// `key=value` pairs separated by `;`, as Substrings until the end.
func parsePairs(_ line: String) -> [(String, String)] {
    var out: [(String, String)] = []
    for part in line.split(separator: ";") {
        let trimmed = part.drop(while: { $0 == " " })
        guard let eq = trimmed.firstIndex(of: "=") else { continue }
        let key = trimmed[trimmed.startIndex..<eq]
        let value = trimmed[trimmed.index(after: eq)...]
        out.append((String(key), String(value)))
    }
    return out
}

func isPalindrome(_ s: String) -> Bool {
    let letters = s.lowercased().filter { $0.isLetter }
    return letters.elementsEqual(letters.reversed())
}

/// Caesar shift of ASCII letters, by their Unicode scalars.
func caesar(_ s: String, by k: Int) -> String {
    var out = String.UnicodeScalarView()
    for u in s.unicodeScalars {
        let v = Int(u.value)
        let shifted: Int
        if v >= 65 && v <= 90 {
            shifted = (v - 65 + k + 26) % 26 + 65
        } else if v >= 97 && v <= 122 {
            shifted = (v - 97 + k + 26) % 26 + 97
        } else {
            shifted = v
        }
        out.append(Unicode.Scalar(UInt32(shifted))!)
    }
    return String(out)
}

/// Each run of equal characters as the character and its length (`aaab` → `a3b1`).
func runLength(_ s: String) -> String {
    var out = ""
    var prev: Character? = nil
    var n = 0
    for c in s {
        if c == prev {
            n += 1
        } else {
            if let p = prev { out += "\(p)\(n)" }
            prev = c
            n = 1
        }
    }
    if let p = prev { out += "\(p)\(n)" }
    return out
}

func acronym(_ s: String) -> String {
    s.split(whereSeparator: { $0 == " " || $0 == "-" })
        .compactMap { $0.first }
        .map { String($0).uppercased() }
        .joined()
}
