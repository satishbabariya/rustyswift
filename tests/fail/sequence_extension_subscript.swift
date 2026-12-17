// An `extension Sequence` body sees `self` as any sequence (#372): a sequence has no subscripts.
// error: value of type 'Self' has no subscripts
// not-error: __S
// not-error: conform to protocol
extension Sequence {
    func head() -> Element { self[0] }
}
print([1].head())
