// `zip(_:_:)`, written in RustySwift (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md). Swift's returns a lazy `Zip2Sequence`; this
// returns the pairs as an Array, as the runtime's did. The arguments are consumed; a `borrow xs`
// argument is read in place, and its elements are copied one at a time (§5.2).

/// The pairs of `sequence1`'s and `sequence2`'s elements, as long as the shorter one.
public func zip<Sequence1: Sequence, Sequence2: Sequence>(_ sequence1: Sequence1, _ sequence2: Sequence2) -> [(Sequence1.Element, Sequence2.Element)] {
    std.iter.zip(sequence1, sequence2).collect()
}
