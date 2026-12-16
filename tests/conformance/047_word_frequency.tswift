// Word frequencies ranked by count, then alphabetically.
let text = """
it was the best of times it was the worst of times
it was the age of wisdom it was the age of foolishness
"""
var freq: [String: Int] = [:]
for word in text.split(whereSeparator: { $0 == " " || $0 == "\n" }) {
    freq[String(word), default: 0] += 1
}
let ranked = freq.sorted { a, b in a.value != b.value ? a.value > b.value : a.key < b.key }
for (word, count) in ranked.prefix(5) {
    print("\(word): \(count)")
}
print("distinct: \(freq.count)")
let longest = freq.keys.max { a, b in a.count < b.count }!
print("longest: \(longest)")
