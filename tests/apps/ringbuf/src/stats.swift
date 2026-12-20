/// Algorithms written once against the protocols, used on rings, arrays and slices alike.
extension RandomAccessCollection where Element: BinaryInteger {
    /// The mean, rounded toward zero.
    func mean() -> Element? {
        guard !isEmpty else { return nil }
        return reduce(0, +) / Element(count)
    }

    /// The middle element after sorting (the lower of the two middles for an even count).
    func median() -> Element? {
        guard !isEmpty else { return nil }
        let s = sorted()
        return s[(s.count - 1) / 2]
    }
}

extension BidirectionalCollection where Element: Equatable {
    /// Whether the collection reads the same both ways.
    var isPalindrome: Bool {
        var i = startIndex
        var j = endIndex
        while i < j {
            formIndex(before: &j)
            if i >= j { break }
            if self[i] != self[j] { return false }
            formIndex(after: &i)
        }
        return true
    }
}

extension Collection {
    /// Consecutive pieces of `size` elements (the last may be shorter).
    func chunks(of size: Int) -> [SubSequence] {
        var out: [SubSequence] = []
        var i = startIndex
        while i != endIndex {
            let j = index(i, offsetBy: size, limitedBy: endIndex) ?? endIndex
            out.append(self[i..<j])
            i = j
        }
        return out
    }
}

/// A moving window over a stream of readings.
func movingAverages<S: Sequence>(_ readings: S, window: Int) -> [Int] where S.Element == Int {
    var ring = Ring<Int>(capacity: window)
    var out: [Int] = []
    for r in readings {
        ring.push(r)
        if ring.isFull {
            out.append(ring.mean()!)
        }
    }
    return out
}
