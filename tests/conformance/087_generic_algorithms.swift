// Ownership: a value kept in two places is passed as `copy x` (valid Swift 5.9+).
// Generic algorithms with Comparable/Hashable constraints: binary search, dedupe preserving
// order, a frequency table sorted by count then key, merging sorted arrays.
func binarySearch<T: Comparable>(_ xs: borrowing [T], _ target: T) -> Int? {
    var lo = 0
    var hi = xs.count - 1
    while lo <= hi {
        let mid = (lo + hi) / 2
        if xs[mid] == target {
            return mid
        } else if xs[mid] < target {
            lo = mid + 1
        } else {
            hi = mid - 1
        }
    }
    return nil
}

func dedupe<T: Hashable>(_ xs: [T]) -> [T] {
    var seen = Set<T>()
    var out: [T] = []
    for x in xs {
        if !seen.contains(x) {
            seen.insert(copy x)
            out.append(x)
        }
    }
    return out
}

func frequencies<T: Hashable & Comparable>(_ xs: [T]) -> [(T, Int)] {
    var counts: [T: Int] = [:]
    for x in xs {
        counts[x, default: 0] += 1
    }
    return counts.sorted { a, b in
        a.value != b.value ? a.value > b.value : a.key < b.key
    }.map { ($0.key, $0.value) }
}

func merge<T: Comparable>(_ a: [T], _ b: [T]) -> [T] {
    var i = 0
    var j = 0
    var out: [T] = []
    while i < a.count && j < b.count {
        if a[i] <= b[j] {
            out.append(a[i])
            i += 1
        } else {
            out.append(b[j])
            j += 1
        }
    }
    out += a[i...]
    out += b[j...]
    return out
}

func minMax<T: Comparable>(_ xs: [T]) -> (min: T, max: T)? {
    guard var lo = xs.first, var hi = xs.first else { return nil }
    for x in xs {
        if x < lo { lo = copy x }
        if x > hi { hi = copy x }
    }
    return (lo, hi)
}

let sorted = [2, 3, 5, 7, 11, 13, 17]
print(binarySearch(sorted, 11)!, binarySearch(sorted, 2)!, binarySearch(sorted, 4) == nil)
print(binarySearch(["ant", "bee", "cat"], "cat")!)
print(dedupe([3, 1, 3, 2, 1, 4]), dedupe(Array("mississippi")))
for (word, n) in frequencies(["b", "a", "c", "a", "b", "d", "a"]) {
    print(word, n)
}
print(frequencies([5, 5, 1]).map { "\($0.0)x\($0.1)" })
print(merge([1, 4, 9], [2, 3, 10, 11]), merge(["a", "c"], ["b"]))
let mm = minMax([4, -2, 8, 0])!
print(mm.min, mm.max, minMax([String]()) == nil)
