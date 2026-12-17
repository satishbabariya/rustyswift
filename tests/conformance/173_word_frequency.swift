// Word frequencies: lowercasing, replacing punctuation by mapping Characters, counting words,
// ranking by count with alphabetical tie-breaking, and a histogram with padded labels.
let text = """
It was the best of times, it was the worst of times; it was the age of wisdom.
"""
let cleaned = String(text.lowercased().map { $0.isLetter || $0 == " " ? $0 : " " })
var freq: [String: Int] = [:]
for w in cleaned.split(separator: " ") {
    freq[String(w), default: 0] += 1
}
let top = freq.sorted { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }
for (word, n) in top.prefix(4) {
    let label = word + String(repeating: " ", count: 6 - word.count)
    print(label + String(repeating: "*", count: n), n)
}
print(freq.count, freq["times"]!, freq["wisdom"] ?? 0, freq["nothing"] ?? 0)
