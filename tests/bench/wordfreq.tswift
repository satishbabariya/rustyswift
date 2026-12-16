// word frequency: build a large text, split it into words, normalize them and count them in a
// dictionary; print the most frequent ones. String-heavy.
let vocabulary = ["The", "quick", "brown", "fox", "jumps", "over", "lazy", "dog", "Swift", "Rust",
                  "ownership", "borrow", "value", "type", "struct", "enum", "protocol", "closure",
                  "café", "naïve", "résumé", "Straße", "über", "señor", "jalapeño", "piñata"]
let punctuation = [",", ".", ";", "!", "?", ""]

var seed = 42
func next() -> Int {
    seed = (seed &* 1103515245 &+ 12345) & 0x7fffffff
    return seed >> 8
}

var text = ""
for i in 0..<2_000_000 {
    text += vocabulary[next() % vocabulary.count]
    text += punctuation[next() % punctuation.count]
    text += i % 12 == 11 ? "\n" : " "
}

var counts: [String: Int] = [:]
var total = 0
for line in text.split(separator: "\n") {
    for raw in line.split(separator: " ") {
        let word = raw.lowercased().filter { $0.isLetter }
        if word.isEmpty {
            continue
        }
        counts[word, default: 0] += 1
        total += 1
    }
}
let top = counts.sorted { a, b in a.value != b.value ? a.value > b.value : a.key < b.key }
print("words: \(total), distinct: \(counts.count)")
for (word, n) in top.prefix(10) {
    print("\(word): \(n)")
}
