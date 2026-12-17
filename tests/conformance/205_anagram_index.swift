// Dictionary and set algorithms: grouping words into anagram classes by sorted-letter key,
// counting letter frequencies, finding words that share no letters, and a two-sum lookup.
// Ownership: arrays are reused with `copy` (valid Swift 5.9+).
let words = ["listen", "silent", "enlist", "google", "gooegl", "cat", "act", "tac", "dog", "inlets"]

var groups: [String: [String]] = [:]
for w in copy words {
    let key = String(w.sorted())
    groups[key, default: []].append(w)
}
let classes = groups.values.filter { $0.count > 1 }.map { $0.sorted() }.sorted { $0[0] < $1[0] }
for c in classes {
    print(c.count, c.joined(separator: " "))
}
print(groups.count, groups.keys.sorted().first!)

var freq: [Character: Int] = [:]
for w in copy words {
    for ch in w {
        freq[ch, default: 0] += 1
    }
}
let top = freq.sorted { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }.prefix(4)
print(top.map { "\($0.key)\($0.value)" }.joined(separator: " "))

var disjoint: [String] = []
let letterSets = words.map { Set($0) }
for i in 0..<words.count {
    for j in (i + 1)..<words.count where letterSets[i].isDisjoint(with: letterSets[j]) {
        disjoint.append("\(words[i])/\(words[j])")
    }
}
print(disjoint.count, disjoint.prefix(3).joined(separator: " "))

func twoSum(_ nums: [Int], _ target: Int) -> (Int, Int)? {
    var seen: [Int: Int] = [:]
    for (i, n) in nums.enumerated() {
        if let j = seen[target - n] {
            return (j, i)
        }
        seen[n] = i
    }
    return nil
}
let nums = [8, 3, 11, 7, 2, 15]
for t in [10, 26, 100] {
    if let pair = twoSum(copy nums, t) {
        print("\(t): \(pair.0),\(pair.1)")
    } else {
        print("\(t): none")
    }
}
