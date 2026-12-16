// A parallel word count: each document is counted in its own child task of a task group,
// the partial dictionaries are merged as they arrive, and the result is printed sorted by
// count, then by word. Merging is commutative, so arrival order does not matter.
// Ownership: each child gets a `copy` of its document (valid Swift 5.9+).
let documents = [
    "the cat sat on the mat",
    "the dog sat on the log",
    "a cat and a dog",
    "the end",
]

func countWords(_ text: String) async -> [String: Int] {
    await Task.yield()
    var counts: [String: Int] = [:]
    for word in text.split(separator: " ") {
        counts[String(word), default: 0] += 1
    }
    return counts
}

func merge(_ into: inout [String: Int], _ part: [String: Int]) {
    for (word, n) in part {
        into[word, default: 0] += n
    }
}

let totals = await withTaskGroup(of: [String: Int].self) { group in
    for doc in copy documents {
        group.addTask { await countWords(copy doc) }
    }
    var all: [String: Int] = [:]
    for await part in group {
        merge(&all, part)
    }
    return all
}

let ranked = totals.sorted { a, b in
    if a.value != b.value { return a.value > b.value }
    return a.key < b.key
}
for (word, n) in ranked.prefix(5) {
    print("\(word): \(n)")
}
print("distinct words: \(totals.count)")
print("total words: \(totals.values.reduce(0, +))")

// the longest document, found in parallel, ties broken by text
let longest = await withTaskGroup(of: (Int, String).self) { group in
    for doc in copy documents {
        group.addTask { (doc.split(separator: " ").count, copy doc) }
    }
    var best: (Int, String) = (0, "")
    for await candidate in group {
        if candidate.0 > best.0 || (candidate.0 == best.0 && candidate.1 < best.1) {
            best = candidate
        }
    }
    return best
}
print("longest: \(longest.1) (\(longest.0) words)")
