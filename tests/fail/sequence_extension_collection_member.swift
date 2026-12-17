// An `extension Sequence` body sees `self` as any sequence (#372): Swift rejects collection
// members there, and so does rustyswift, in Swift's words.
// error: value of type 'Self' has no member 'count'
// not-error: __S
// not-error: SequenceView
extension Sequence {
    func n() -> Int { self.count }
}
print([1].n())
