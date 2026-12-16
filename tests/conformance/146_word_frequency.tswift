// Word statistics over a paragraph: normalisation (lowercase, letters and apostrophes only),
// frequency counts, ranking by count then alphabetically, stop-word filtering, longest
// words, and bigrams.
// Ownership: the word list is counted from a `copy` because it is used again (valid Swift 5.9+).
let text = """
The quick brown fox jumps over the lazy dog. The dog sleeps; the fox doesn't!
A fox, a dog, and THE end: the quick quick brown fox.
"""

let stopWords: Set<String> = ["the", "a", "and", "over"]

func words(_ s: String) -> [String] {
    s.lowercased()
        .split(whereSeparator: { !($0.isLetter || $0 == "'") })
        .map { String($0) }
}

let all = words(text)
print("words:", all.count, "distinct:", Set(all).count)

var freq: [String: Int] = [:]
for w in copy all {
    freq[w, default: 0] += 1
}
let ranked = freq.sorted { a, b in
    a.value != b.value ? a.value > b.value : a.key < b.key
}
print("top 5:", ranked.prefix(5).map { "\($0.key)×\($0.value)" }.joined(separator: ", "))

let content = ranked.filter { !stopWords.contains($0.key) }
print("content top 3:", content.prefix(3).map { $0.key })

let longest = Set(all).sorted { a, b in a.count != b.count ? a.count > b.count : a < b }
print("longest:", Array(longest.prefix(3)))

var bigrams: [String: Int] = [:]
for (a, b) in zip(all, all.dropFirst()) {
    bigrams["\(a) \(b)", default: 0] += 1
}
let repeated = bigrams.filter { $0.value > 1 }.keys.sorted()
print("repeated bigrams:", repeated)

let byLength = Dictionary(grouping: Set(all), by: { $0.count })
for len in byLength.keys.sorted() where len >= 5 {
    print(len, byLength[len]!.sorted())
}
let singletons = freq.filter { $0.value == 1 }.count
print("used once: \(singletons) of \(freq.count)")
