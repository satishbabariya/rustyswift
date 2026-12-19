// The throwing forms of the standard library's `rethrows` algorithms, written in RustySwift (the
// crate `rustyswift_core`). Swift declares `sorted(by:)`, `reduce`, `min(by:)`, … `rethrows`: the
// call throws only if its closure does. RustySwift compiles each algorithm twice instead: the
// plain one (`sorted(by:)`, with a closure that cannot throw, in `Sequence.swift`, `Partition.swift`
// and the runtime) and its throwing twin here, `ts_rethrows_sorted(by:)`, which the compiler calls
// for a closure that throws (`try xs.sorted { try key($0) < key($1) }`; `lower/expr.rs`,
// `rethrows_twin`). The first error the closure throws stops the algorithm and is the call's
// error, as in Swift; a call with a closure that does not throw runs the plain algorithm,
// unchanged. A twin calls the closure in the order Swift's algorithm does, so the error is the
// same one Swift throws. The twins are not part of the API: the names are the compiler's.

extension Sequence {
    /// `min(by:)`: the first of the smallest elements.
    public func ts_rethrows_min(by areInIncreasingOrder: (Element, Element) throws -> Bool) throws -> Element? {
        var it = makeIterator()
        guard var result = it.next() else {
            return nil
        }
        while let e = it.next() {
            if try areInIncreasingOrder(e, result) {
                result = e
            }
        }
        return result
    }

    /// `max(by:)`: the last of the largest elements.
    public func ts_rethrows_max(by areInIncreasingOrder: (Element, Element) throws -> Bool) throws -> Element? {
        var it = makeIterator()
        guard var result = it.next() else {
            return nil
        }
        while let e = it.next() {
            if try areInIncreasingOrder(result, e) {
                result = e
            }
        }
        return result
    }

    /// `sorted(by:)` (stable, as the plain one).
    public func ts_rethrows_sorted(by areInIncreasingOrder: (Element, Element) throws -> Bool) throws -> [Element] {
        var result = Array(self)
        let n = result.count
        if n < 2 {
            return result
        }
        // up to 20 elements, Swift's insertion sort, so the closure sees the pairs Swift's does
        if n <= 20 {
            var sortedEnd = 1
            while sortedEnd < n {
                var i = sortedEnd
                while i > 0 {
                    if !(try areInIncreasingOrder(result[i], result[i - 1])) {
                        break
                    }
                    result.swapAt(i, i - 1)
                    i -= 1
                }
                sortedEnd += 1
            }
            return result
        }
        // more, a stable merge sort
        var src = result
        var dst = result
        var width = 1
        while width < n {
            var lo = 0
            while lo < n {
                let mid = lo + width < n ? lo + width : n
                let hi = lo + 2 * width < n ? lo + 2 * width : n
                var i = lo
                var j = mid
                var k = lo
                while i < mid && j < hi {
                    if try areInIncreasingOrder(src[j], src[i]) {
                        dst[k] = src[j]
                        j += 1
                    } else {
                        dst[k] = src[i]
                        i += 1
                    }
                    k += 1
                }
                while i < mid {
                    dst[k] = src[i]
                    i += 1
                    k += 1
                }
                while j < hi {
                    dst[k] = src[j]
                    j += 1
                    k += 1
                }
                lo = hi
            }
            swap(&src, &dst)
            width *= 2
        }
        return src
    }

    /// `reduce(_:_:)`.
    public func ts_rethrows_reduce<T>(_ initialResult: T, _ nextPartialResult: (T, Element) throws -> T) throws -> T {
        var acc = initialResult
        for e in self {
            acc = try nextPartialResult(acc, e)
        }
        return acc
    }

    /// `reduce(into:_:)`.
    public func ts_rethrows_reduce<T>(into initialResult: T, _ updateAccumulatingResult: (inout T, Element) throws -> Void) throws -> T {
        var acc = initialResult
        for e in self {
            try updateAccumulatingResult(&acc, e)
        }
        return acc
    }

    /// `count(where:)`.
    public func ts_rethrows_count(where predicate: (Element) throws -> Bool) throws -> Int {
        var n = 0
        for e in self {
            if try predicate(e) {
                n += 1
            }
        }
        return n
    }

    /// `flatMap(_:)`: the elements of the sequences `transform` returns, in order.
    public func ts_rethrows_flatMap<SegmentOfResult: Sequence>(_ transform: (Element) throws -> SegmentOfResult) throws -> [SegmentOfResult.Element] {
        var result: [SegmentOfResult.Element] = []
        for e in self {
            result.append(contentsOf: try transform(e))
        }
        return result
    }

    /// `elementsEqual(_:by:)`: pairs compared in order until one is not equivalent.
    public func ts_rethrows_elementsEqual<OtherSequence: Sequence>(_ other: OtherSequence, by areEquivalent: (Element, OtherSequence.Element) throws -> Bool) throws -> Bool {
        var it = makeIterator()
        var ot = other.makeIterator()
        while let e = it.next() {
            guard let o = ot.next() else {
                return false
            }
            if !(try areEquivalent(e, o)) {
                return false
            }
        }
        return ot.next() == nil
    }

    /// `starts(with:by:)`.
    public func ts_rethrows_starts<PossiblePrefix: Sequence>(with possiblePrefix: PossiblePrefix, by areEquivalent: (Element, PossiblePrefix.Element) throws -> Bool) throws -> Bool {
        var it = makeIterator()
        var pt = possiblePrefix.makeIterator()
        while let p = pt.next() {
            guard let e = it.next() else {
                return false
            }
            if !(try areEquivalent(e, p)) {
                return false
            }
        }
        return true
    }

    /// `lexicographicallyPrecedes(_:by:)`.
    public func ts_rethrows_lexicographicallyPrecedes<OtherSequence: Sequence>(_ other: OtherSequence, by areInIncreasingOrder: (Element, Element) throws -> Bool) throws -> Bool where OtherSequence.Element == Element {
        var it = makeIterator()
        var ot = other.makeIterator()
        while let e = it.next() {
            guard let o = ot.next() else {
                return false
            }
            if try areInIncreasingOrder(e, o) {
                return true
            }
            if try areInIncreasingOrder(o, e) {
                return false
            }
        }
        return ot.next() != nil
    }
}

// The array-like ones: the results are Arrays, as the plain ones' (`Sequence.swift`).
@_arrayLike
extension Sequence {
    /// `prefix(while:)`: the predicate is not called after the first element that fails it.
    public func ts_rethrows_prefix(while predicate: (Element) throws -> Bool) throws -> [Element] {
        var result: [Element] = []
        for e in self {
            if !(try predicate(e)) {
                break
            }
            result.append(e)
        }
        return result
    }

    /// `drop(while:)`.
    public func ts_rethrows_drop(while predicate: (Element) throws -> Bool) throws -> [Element] {
        var it = makeIterator()
        while let e = it.next() {
            if !(try predicate(e)) {
                var result = [e]
                while let rest = it.next() {
                    result.append(rest)
                }
                return result
            }
        }
        return []
    }

    /// `last(where:)`: searched from the end, as Swift's (a `BidirectionalCollection`'s).
    public func ts_rethrows_last(where predicate: (Element) throws -> Bool) throws -> Element? {
        let all = Array(self)
        var i = all.count
        while i > 0 {
            i -= 1
            if try predicate(all[i]) {
                return all[i]
            }
        }
        return nil
    }

    /// `lastIndex(where:)`: searched from the end.
    public func ts_rethrows_lastIndex(where predicate: (Element) throws -> Bool) throws -> Int? {
        let all = Array(self)
        var i = all.count
        while i > 0 {
            i -= 1
            if try predicate(all[i]) {
                return i
            }
        }
        return nil
    }

    /// `split(maxSplits:omittingEmptySubsequences:whereSeparator:)`: no element is tested once
    /// `maxSplits` pieces are split off.
    public func ts_rethrows_split(maxSplits: Int, omittingEmptySubsequences: Bool, whereSeparator isSeparator: (Element) throws -> Bool) throws -> [[Element]] {
        if maxSplits < 0 {
            fatalError("Must take zero or more splits")
        }
        var result: [[Element]] = []
        var piece: [Element] = []
        var splits = 0
        for e in self {
            if splits < maxSplits && (try isSeparator(e)) {
                if !omittingEmptySubsequences || !piece.isEmpty {
                    result.append(piece)
                    piece = []
                    splits += 1
                }
            } else {
                piece.append(e)
            }
        }
        if !omittingEmptySubsequences || !piece.isEmpty {
            result.append(piece)
        }
        return result
    }

    /// `split(whereSeparator:)`.
    public func ts_rethrows_split(whereSeparator isSeparator: (Element) throws -> Bool) throws -> [[Element]] {
        try ts_rethrows_split(maxSplits: Int.max, omittingEmptySubsequences: true, whereSeparator: isSeparator)
    }

    /// `split(maxSplits:whereSeparator:)`.
    public func ts_rethrows_split(maxSplits: Int, whereSeparator isSeparator: (Element) throws -> Bool) throws -> [[Element]] {
        try ts_rethrows_split(maxSplits: maxSplits, omittingEmptySubsequences: true, whereSeparator: isSeparator)
    }

    /// `split(omittingEmptySubsequences:whereSeparator:)`.
    public func ts_rethrows_split(omittingEmptySubsequences: Bool, whereSeparator isSeparator: (Element) throws -> Bool) throws -> [[Element]] {
        try ts_rethrows_split(maxSplits: Int.max, omittingEmptySubsequences: omittingEmptySubsequences, whereSeparator: isSeparator)
    }
}

extension Array {
    /// `partition(by:)`, Swift's algorithm as the plain one's (`Partition.swift`): on an error
    /// the elements swapped so far stay swapped.
    public mutating func ts_rethrows_partition(by belongsInSecondPartition: (Element) throws -> Bool) throws -> Int {
        var lo = 0
        var hi = count
        while true {
            while true {
                if lo == hi {
                    return lo
                }
                if try belongsInSecondPartition(self[lo]) {
                    break
                }
                lo += 1
            }
            while true {
                hi -= 1
                if lo == hi {
                    return lo
                }
                if !(try belongsInSecondPartition(self[hi])) {
                    break
                }
            }
            swapAt(lo, hi)
            lo += 1
        }
    }

    /// `sort(by:)`. Up to 20 elements, Swift's insertion sort, in place: on an error the array is
    /// partly sorted, as Swift's; more, sorted into a copy, so on an error it is left as it was.
    public mutating func ts_rethrows_sort(by areInIncreasingOrder: (Element, Element) throws -> Bool) throws {
        let n = count
        if n <= 20 {
            var sortedEnd = 1
            while sortedEnd < n {
                var i = sortedEnd
                while i > 0 {
                    if !(try areInIncreasingOrder(self[i], self[i - 1])) {
                        break
                    }
                    swapAt(i, i - 1)
                    i -= 1
                }
                sortedEnd += 1
            }
            return
        }
        let sorted = try ts_rethrows_sorted(by: areInIncreasingOrder)
        var i = 0
        for e in sorted {
            self[i] = e
            i += 1
        }
    }
}

// A String's: its pieces are Strings, as the plain ones' (the runtime's `split(whereSeparator:)`,
// `prefix(while:)`, `drop(while:)`).
extension String {
    /// `split(whereSeparator:)`: the pieces between the separators, empty ones left out.
    public func ts_rethrows_string_split(whereSeparator isSeparator: (Character) throws -> Bool) throws -> [String] {
        var result: [String] = []
        var piece = ""
        for c in self {
            if try isSeparator(c) {
                if !piece.isEmpty {
                    result.append(piece)
                    piece = ""
                }
            } else {
                piece.append(c)
            }
        }
        if !piece.isEmpty {
            result.append(piece)
        }
        return result
    }

    /// `prefix(while:)`.
    public func ts_rethrows_string_prefix(while predicate: (Character) throws -> Bool) throws -> String {
        var result = ""
        for c in self {
            if !(try predicate(c)) {
                break
            }
            result.append(c)
        }
        return result
    }

    /// `drop(while:)`.
    public func ts_rethrows_string_drop(while predicate: (Character) throws -> Bool) throws -> String {
        var result = ""
        var dropping = true
        for c in self {
            if dropping {
                if try predicate(c) {
                    continue
                }
                dropping = false
            }
            result.append(c)
        }
        return result
    }
}
