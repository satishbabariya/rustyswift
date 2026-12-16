// Generic functions with constraints: top-k for Comparable, a histogram for Hashable, the mode
// with Hashable & Comparable tie-breaking, a three-parameter zipWith, and a binary search.
// Ownership: binarySearch borrows the array (valid Swift 5.9+).
func topK<T: Comparable>(_ xs: [T], _ k: Int) -> [T] {
    Array(xs.sorted(by: >).prefix(k))
}

func histogram<T: Hashable>(_ xs: [T]) -> [T: Int] {
    var h: [T: Int] = [:]
    for x in xs {
        h[x, default: 0] += 1
    }
    return h
}

func mode<T: Hashable & Comparable>(_ xs: [T]) -> T? {
    let h = histogram(xs)
    return h.max { a, b in a.value != b.value ? a.value < b.value : a.key > b.key }?.key
}

func zipWith<A, B, C>(_ a: [A], _ b: [B], _ f: (A, B) -> C) -> [C] {
    var out: [C] = []
    for i in 0..<min(a.count, b.count) {
        out.append(f(a[i], b[i]))
    }
    return out
}

func binarySearch<T: Comparable>(_ xs: borrowing [T], _ target: T) -> Int? {
    var lo = 0
    var hi = xs.count - 1
    while lo <= hi {
        let mid = (lo + hi) / 2
        if xs[mid] == target {
            return mid
        }
        if xs[mid] < target {
            lo = mid + 1
        } else {
            hi = mid - 1
        }
    }
    return nil
}

print(topK([5, 1, 9, 3, 7], 3), topK(["pear", "apple", "fig"], 2))
let h = histogram(["a", "b", "a", "c", "b", "a"])
print(h.keys.sorted().map { "\($0)\(h[$0]!)" })
print(mode([3, 1, 3, 2, 1]) ?? -1, mode(["x", "y", "y", "x", "z"]) ?? "-", mode([Int]()) == nil)
print(zipWith([1, 2, 3], ["a", "b"]) { "\($0)\($1)" }, zipWith([1, 2], [10, 20]) { $0 * $1 })
let primes = [2, 3, 5, 7, 11, 13]
print(binarySearch(primes, 7) ?? -1, binarySearch(primes, 4) ?? -1, binarySearch(["a", "c", "e"], "e") ?? -1)
