// `partition(by:)`, written in RustySwift (the crate `rustyswift_core`). Swift's own version is in
// its stdlib's `Partition.swift`: `MutableCollection where Self: BidirectionalCollection`, which
// walks in from both ends. This is that algorithm, so the order of the elements afterwards is
// Swift's too.

extension Array {
    /// Reorders the elements so that the ones that satisfy the predicate come after the ones
    /// that do not, and returns the index of the first of them.
    @inlinable
    public mutating func partition(by belongsInSecondPartition: (Element) -> Bool) -> Int {
        var lo = 0
        var hi = count
        while true {
            while true {
                if lo == hi {
                    return lo
                }
                if belongsInSecondPartition(self[lo]) {
                    break
                }
                lo += 1
            }
            while true {
                hi -= 1
                if lo == hi {
                    return lo
                }
                if !belongsInSecondPartition(self[hi]) {
                    break
                }
            }
            swapAt(lo, hi)
            lo += 1
        }
    }
}
