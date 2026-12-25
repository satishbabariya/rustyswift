// Swift's `Sequence` algorithms, written in RustySwift (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md §2.13). Swift's own versions are in its stdlib's
// `SequenceAlgorithms.swift` and `Sequence.swift`.
//
// The extension is implemented for every receiver of the runtime's algorithms (#470): Arrays,
// ranges and other iterators, Sets, Dictionaries, Strings, the program's own sequences, a value
// of a generic `S: Sequence` and `self` in a program's `extension Sequence`. `for e in self`
// reads the elements by value, without copying the sequence; a loop that stops early by `return`
// iterates internally (`try_for_each`), as Rust's `any` does, so a closed range or a Set is stepped
// as fast as by the runtime's version. An algorithm that carries a value from element to element
// (`reduce`, `min()`, `count(where:)`) is a `fold` of the elements, `ts_elems()`, for the same
// reason: a closure cannot give back a value it captured.

extension Sequence {
    /// Whether some element satisfies `predicate`; it stops at the first that does.
    @inlinable
    public func contains(where predicate: (Element) -> Bool) -> Bool {
        for e in self {
            if predicate(e) {
                return true
            }
        }
        return false
    }

    /// Whether every element satisfies `predicate`; it stops at the first that does not.
    @inlinable
    public func allSatisfy(_ predicate: (Element) -> Bool) -> Bool {
        for e in self {
            if !predicate(e) {
                return false
            }
        }
        return true
    }

    /// The first element that satisfies `predicate`.
    @inlinable
    public func first(where predicate: (Element) -> Bool) -> Element? {
        for e in self {
            if predicate(e) {
                return e
            }
        }
        return nil
    }

    /// Calls `body` on each element in turn. When `body` throws, the caller's wrapper records the
    /// error and stops the algorithm (`ts_try_stopped()`), so the next element is not taken.
    @inlinable
    public func forEach(_ body: (Element) -> Void) {
        for e in self {
            body(e)
            if rustyswift_rt.errors.ts_try_stopped() {
                return
            }
        }
    }

    /// The offset of the first element that satisfies `predicate`.
    @inlinable
    public func firstIndex(where predicate: (Element) -> Bool) -> Int? {
        var i = 0
        for e in self {
            if predicate(e) {
                return i
            }
            i += 1
        }
        return nil
    }

    /// The first element.
    @inlinable
    public var first: Element? { ts_first_element() }

    /// A count no greater than the number of elements: the count of an Array, a range, a `Set`,
    /// a `Dictionary` and a `String`, and 0 for a sequence that does not know its length (the
    /// receiver's size hint, `ts_underestimated_count()`).
    @inlinable
    public var underestimatedCount: Int { ts_underestimated_count() }

    /// The first of the smallest elements by `areInIncreasingOrder`, or `nil` if there are none.
    /// The comparator borrows the two elements it orders, so that ordering copies none.
    @inlinable
    public func min(by areInIncreasingOrder: (borrowing Element, borrowing Element) -> Bool) -> Element? {
        ts_elems().fold(nil) { (result: Element?, e: Element) -> Element? in
            if let m = result {
                return areInIncreasingOrder(e, m) ? e : m
            }
            return e
        }
    }

    /// The first of the largest elements by `areInIncreasingOrder`, or `nil` if there are none.
    @inlinable
    public func max(by areInIncreasingOrder: (borrowing Element, borrowing Element) -> Bool) -> Element? {
        ts_elems().fold(nil) { (result: Element?, e: Element) -> Element? in
            if let m = result {
                return areInIncreasingOrder(m, e) ? e : m
            }
            return e
        }
    }

    /// The elements, sorted by `areInIncreasingOrder` (stable: equal elements keep their order).
    @inlinable
    public func sorted(by areInIncreasingOrder: (borrowing Element, borrowing Element) -> Bool) -> [Element] {
        var result = Array(self)
        result.sort(by: areInIncreasingOrder)
        return result
    }

    /// The number of elements that satisfy `predicate`.
    @inlinable
    public func count(where predicate: (Element) -> Bool) -> Int {
        ts_elems().fold(0) { (n: Int, e: Element) -> Int in predicate(e) ? n + 1 : n }
    }

    /// `nextPartialResult(… nextPartialResult(initialResult, e0) …, eN)`.
    @inlinable
    public func reduce<T>(_ initialResult: T, _ nextPartialResult: (T, Element) -> T) -> T {
        ts_elems().fold(consume initialResult, nextPartialResult)
    }

    /// `updateAccumulatingResult` applied to a copy of `initialResult` and each element in turn.
    /// (Not `@inlinable`: the runtime's version was not `#[inline]`, and with the hint LLVM
    /// inlines a `Dictionary` update's closure differently, 4% slower.)
    public func reduce<T>(into initialResult: T, _ updateAccumulatingResult: (inout T, Element) -> Void) -> T {
        var acc = initialResult
        for e in self {
            updateAccumulatingResult(&acc, e)
        }
        return acc
    }

    /// Whether `self` and `other` have equivalent elements, in the same order: the pairs are
    /// compared in order until one is not equivalent.
    public func elementsEqual<OtherSequence: Sequence>(_ other: OtherSequence, by areEquivalent: (Element, OtherSequence.Element) -> Bool) -> Bool {
        var it = makeIterator()
        var ot = other.makeIterator()
        while let e = it.next() {
            guard let o = ot.next() else {
                return false
            }
            if !areEquivalent(e, o) {
                return false
            }
        }
        return ot.next() == nil
    }

    /// Whether the first elements of `self` are equivalent to the elements of `possiblePrefix`.
    public func starts<PossiblePrefix: Sequence>(with possiblePrefix: PossiblePrefix, by areEquivalent: (Element, PossiblePrefix.Element) -> Bool) -> Bool {
        var it = makeIterator()
        var pt = possiblePrefix.makeIterator()
        while let p = pt.next() {
            guard let e = it.next() else {
                return false
            }
            if !areEquivalent(e, p) {
                return false
            }
        }
        return true
    }

    /// Whether `self` orders before `other` by `areInIncreasingOrder`: the first pair that is
    /// ordered either way decides, and a proper prefix precedes.
    public func lexicographicallyPrecedes<OtherSequence: Sequence>(_ other: OtherSequence, by areInIncreasingOrder: (Element, Element) -> Bool) -> Bool where OtherSequence.Element == Element {
        var it = makeIterator()
        var ot = other.makeIterator()
        while let e = it.next() {
            guard let o = ot.next() else {
                return false
            }
            if areInIncreasingOrder(e, o) {
                return true
            }
            if areInIncreasingOrder(o, e) {
                return false
            }
        }
        return ot.next() != nil
    }
}

extension Sequence where Element: Comparable {
    /// The elements in increasing order (stable).
    @inlinable
    public func sorted() -> [Element] {
        var result = Array(self)
        result.sort()
        return result
    }

    /// The first of the smallest elements, or `nil` if there are none.
    @inlinable
    public func min() -> Element? {
        ts_elems().fold(nil) { (result: Element?, e: Element) -> Element? in
            if let m = result {
                return e < m ? e : m
            }
            return e
        }
    }

    /// The first of the largest elements, or `nil` if there are none.
    @inlinable
    public func max() -> Element? {
        ts_elems().fold(nil) { (result: Element?, e: Element) -> Element? in
            if let m = result {
                return m < e ? e : m
            }
            return e
        }
    }
}

// The element searches are for the array-like receivers (Arrays, ranges and other iterators, the
// program's own sequences, a generic `S: Sequence`): a `Set`, a `Dictionary` and a `String` have
// their own `contains` (#470). `borrowing Element` takes an element or a borrow of one.
@_arrayLike
extension Sequence where Element: Equatable {
    /// Whether some element equals `element`; it stops at the first that does.
    public func contains(_ element: borrowing Element) -> Bool {
        for e in self {
            if e == element {
                return true
            }
        }
        return false
    }

    /// The offset of the first element equal to `element`.
    public func firstIndex(of element: borrowing Element) -> Int? {
        var i = 0
        for e in self {
            if e == element {
                return i
            }
            i += 1
        }
        return nil
    }

    /// `firstIndex(of:)` (deprecated in Swift).
    public func index(of element: borrowing Element) -> Int? {
        firstIndex(of: element)
    }

    /// The offset of the last element equal to `element`.
    public func lastIndex(of element: borrowing Element) -> Int? {
        var result: Int? = nil
        var i = 0
        for e in self {
            if e == element {
                result = i
            }
            i += 1
        }
        return result
    }
}

// The comparisons with another sequence step through both: `makeIterator()` is the receiver's
// elements (`SwiftElements::ts_elems`) and the other sequence's, by value (#470).
@_arrayLike
extension Sequence where Element: Equatable {
    /// Whether the first elements of `self` are those of `possiblePrefix`.
    public func starts<PossiblePrefix: Sequence & ~Copyable>(with possiblePrefix: PossiblePrefix) -> Bool where PossiblePrefix.Element == Element {
        var it = makeIterator()
        var pt = possiblePrefix.makeIterator()
        while let p = pt.next() {
            guard let e = it.next() else {
                return false
            }
            if e != p {
                return false
            }
        }
        return true
    }

    /// Whether `self` and `other` have equal elements, in the same order.
    public func elementsEqual<OtherSequence: Sequence & ~Copyable>(_ other: OtherSequence) -> Bool where OtherSequence.Element == Element {
        var it = makeIterator()
        var ot = other.makeIterator()
        while let e = it.next() {
            guard let o = ot.next() else {
                return false
            }
            if e != o {
                return false
            }
        }
        return ot.next() == nil
    }
}

@_arrayLike
extension Sequence where Element: Comparable {
    /// Whether `self` orders before `other`: the first unequal pair decides, and a proper prefix
    /// precedes.
    public func lexicographicallyPrecedes<OtherSequence: Sequence & ~Copyable>(_ other: OtherSequence) -> Bool where OtherSequence.Element == Element {
        var it = makeIterator()
        var ot = other.makeIterator()
        while let e = it.next() {
            guard let o = ot.next() else {
                return false
            }
            if e < o {
                return true
            }
            if o < e {
                return false
            }
        }
        return ot.next() != nil
    }
}

// A String's comparisons with another sequence of Characters (a String, a Substring, an Array of
// Characters): the array-like ones above are not a String's. Its `starts(with:)` of text is the
// runtime's (`SwiftString`); this one takes any other sequence of Characters.
extension String {
    /// Whether the first Characters of `self` are those of `possiblePrefix`.
    public func starts<PossiblePrefix: Sequence & ~Copyable>(with possiblePrefix: PossiblePrefix) -> Bool where PossiblePrefix.Element == Character {
        var want: [Character] = []
        for p in possiblePrefix {
            want.append(p)
        }
        var i = 0
        for e in self {
            if i == want.count {
                return true
            }
            if e != want[i] {
                return false
            }
            i += 1
        }
        return i == want.count
    }

    /// Whether `self` and `other` have equal Characters, in the same order.
    public func elementsEqual<OtherSequence: Sequence & ~Copyable>(_ other: OtherSequence) -> Bool where OtherSequence.Element == Character {
        var theirs: [Character] = []
        for o in other {
            theirs.append(o)
        }
        var i = 0
        for e in self {
            if i == theirs.count || e != theirs[i] {
                return false
            }
            i += 1
        }
        return i == theirs.count
    }

    /// Whether `self` orders before `other`, Character by Character.
    public func lexicographicallyPrecedes<OtherSequence: Sequence & ~Copyable>(_ other: OtherSequence) -> Bool where OtherSequence.Element == Character {
        var theirs: [Character] = []
        for o in other {
            theirs.append(o)
        }
        var i = 0
        for e in self {
            if i == theirs.count {
                return false
            }
            if e < theirs[i] {
                return true
            }
            if theirs[i] < e {
                return false
            }
            i += 1
        }
        return i < theirs.count
    }
}

// `split`: the pieces between separators, as Arrays (Swift's are `ArraySlice`s). Each form is its
// own overload, as a call names the arguments it gives (#470).
@_arrayLike
extension Sequence where Element: Equatable {
    /// The pieces between the elements equal to `separator`, at most `maxSplits + 1` of them;
    /// empty pieces are left out if `omittingEmptySubsequences`.
    @track_caller
    public func split(separator: borrowing Element, maxSplits: Int, omittingEmptySubsequences: Bool) -> [[Element]] {
        if maxSplits < 0 {
            fatalError("Must take zero or more splits")
        }
        var result: [[Element]] = []
        var piece: [Element] = []
        var splits = 0
        for e in self {
            if splits < maxSplits && e == separator {
                if !omittingEmptySubsequences || !piece.isEmpty {
                    result.append(consume piece)
                    piece = []
                    splits += 1
                }
            } else {
                piece.append(consume e)
            }
        }
        if !omittingEmptySubsequences || !piece.isEmpty {
            result.append(consume piece)
        }
        return result
    }

    /// The pieces between the elements equal to `separator`, empty pieces left out.
    public func split(separator: borrowing Element) -> [[Element]] {
        split(separator: separator, maxSplits: Int.max, omittingEmptySubsequences: true)
    }

    /// `split(separator:)`, at most `maxSplits + 1` pieces.
    @track_caller
    public func split(separator: borrowing Element, maxSplits: Int) -> [[Element]] {
        split(separator: separator, maxSplits: maxSplits, omittingEmptySubsequences: true)
    }

    /// `split(separator:)`, keeping empty pieces unless `omittingEmptySubsequences`.
    public func split(separator: borrowing Element, omittingEmptySubsequences: Bool) -> [[Element]] {
        split(separator: separator, maxSplits: Int.max, omittingEmptySubsequences: omittingEmptySubsequences)
    }
}

@_arrayLike
extension Sequence {
    /// The pieces between the elements that satisfy `isSeparator`, at most `maxSplits + 1` of
    /// them; empty pieces are left out if `omittingEmptySubsequences`.
    @track_caller
    public func split(maxSplits: Int, omittingEmptySubsequences: Bool, whereSeparator isSeparator: (Element) -> Bool) -> [[Element]] {
        if maxSplits < 0 {
            fatalError("Must take zero or more splits")
        }
        var result: [[Element]] = []
        var piece: [Element] = []
        var splits = 0
        for e in self {
            if splits < maxSplits && isSeparator(e) {
                if !omittingEmptySubsequences || !piece.isEmpty {
                    result.append(consume piece)
                    piece = []
                    splits += 1
                }
            } else {
                piece.append(consume e)
            }
        }
        if !omittingEmptySubsequences || !piece.isEmpty {
            result.append(consume piece)
        }
        return result
    }

    /// The pieces between the elements that satisfy `isSeparator`, empty pieces left out.
    public func split(whereSeparator isSeparator: (Element) -> Bool) -> [[Element]] {
        split(maxSplits: Int.max, omittingEmptySubsequences: true, whereSeparator: isSeparator)
    }

    /// `split(whereSeparator:)`, at most `maxSplits + 1` pieces.
    @track_caller
    public func split(maxSplits: Int, whereSeparator isSeparator: (Element) -> Bool) -> [[Element]] {
        split(maxSplits: maxSplits, omittingEmptySubsequences: true, whereSeparator: isSeparator)
    }

    /// `split(whereSeparator:)`, keeping empty pieces unless `omittingEmptySubsequences`.
    public func split(omittingEmptySubsequences: Bool, whereSeparator isSeparator: (Element) -> Bool) -> [[Element]] {
        split(maxSplits: Int.max, omittingEmptySubsequences: omittingEmptySubsequences, whereSeparator: isSeparator)
    }
}

// The array-like slices and searches from the end, as Arrays (#470).
@_arrayLike
extension Sequence {
    /// The last element.
    public var last: Element? { ts_last_element() }

    /// The last element that satisfies `predicate`.
    public func last(where predicate: (Element) -> Bool) -> Element? {
        var result: Element? = nil
        for e in self {
            if predicate(e) {
                result = consume e
            }
        }
        return result
    }

    /// The offset of the last element that satisfies `predicate`.
    public func lastIndex(where predicate: (Element) -> Bool) -> Int? {
        var result: Int? = nil
        var i = 0
        for e in self {
            if predicate(e) {
                result = i
            }
            i += 1
        }
        return result
    }

    /// The longest prefix whose elements satisfy `predicate`.
    public func prefix(while predicate: (Element) -> Bool) -> [Element] {
        var result: [Element] = []
        for e in self {
            if !predicate(e) {
                break
            }
            result.append(consume e)
        }
        return result
    }

    /// The elements after the longest prefix whose elements satisfy `predicate`.
    public func drop(while predicate: (Element) -> Bool) -> [Element] {
        var it = makeIterator()
        while let e = it.next() {
            if !predicate(e) {
                var result = [e]
                while let rest = it.next() {
                    result.append(rest)
                }
                return result
            }
        }
        return []
    }

    /// The elements after the longest prefix whose elements satisfy `predicate`
    /// (the same as `drop(while:)`).
    public func trimmingPrefix(while predicate: (Element) -> Bool) -> [Element] {
        return drop(while: predicate)
    }

    /// The elements in reverse order.
    public func reversed() -> [Element] {
        var result = Array(self)
        result.reverse()
        return result
    }

    /// swift-algorithms' `chunks(ofCount:)`: consecutive Arrays of `size` elements (the last may
    /// be shorter).
    @track_caller
    public func chunks(ofCount size: Int) -> [[Element]] {
        if size <= 0 {
            fatalError("chunks(ofCount:) needs a count greater than 0")
        }
        var result: [[Element]] = []
        var chunk: [Element] = []
        for e in self {
            chunk.append(consume e)
            if chunk.count == size {
                result.append(consume chunk)
                chunk = []
            }
        }
        if !chunk.isEmpty {
            result.append(consume chunk)
        }
        return result
    }
}

// `filter` and the Array-returning slices from either end (#470). They allocate as the runtime's
// versions did: `prefix(_:)` appends the receiver's iterator bounded to `maxLength` (the runtime's
// `ts_prefix_iterator`, Rust's `Take`), and `dropFirst(_:)` the rest of the receiver's iterator;
// `append(contentsOf:)` reserves the size hint once and fills an Array or a range's elements
// without a check an element. `suffix(_:)` and `dropLast(_:)` copy the receiver (`Array(self)`)
// and shorten the copy. `filter` reserves nothing, as neither Swift's nor the runtime's did: the
// receiver's count would hold memory for the elements it leaves out.
@_arrayLike
extension Sequence {
    /// The elements that satisfy `isIncluded`, in order. When `isIncluded` throws, the caller's
    /// wrapper records the error and answers `false`, and the loop stops (`ts_try_stopped()`), so
    /// the next element is not taken. The inner loop looks for the next element to keep, as
    /// Rust's `Iterator::find` does: the check is on the path of the elements left out only, and
    /// LLVM keeps the search as tight as the runtime's `filter` adaptor.
    public func filter(_ isIncluded: (Element) -> Bool) -> [Element] {
        var result: [Element] = []
        var it = makeIterator()
        search: while let first = it.next() {
            var e = first
            while !isIncluded(e) {
                if rustyswift_rt.errors.ts_try_stopped() {
                    break search
                }
                guard let next = it.next() else {
                    break search
                }
                e = next
            }
            result.append(consume e)
        }
        return result
    }

    /// The first `maxLength` elements, or all of them if there are fewer.
    @track_caller
    public func prefix(_ maxLength: Int) -> [Element] {
        if maxLength < 0 {
            fatalError("Can't take a negative number of elements")
        }
        var result: [Element] = []
        result.append(contentsOf: rustyswift_rt.sequence.ts_prefix_iterator(makeIterator(), maxLength))
        return result
    }

    /// The last `maxLength` elements, or all of them if there are fewer.
    @track_caller
    public func suffix(_ maxLength: Int) -> [Element] {
        if maxLength < 0 {
            fatalError("Can't take a negative number of elements")
        }
        var result = Array(self)
        if maxLength < result.count {
            result.removeFirst(result.count - maxLength)
        }
        return result
    }

    /// Every element but the first.
    public func dropFirst() -> [Element] {
        dropFirst(1)
    }

    /// Every element but the first `k`. (Its Rust name is `ts_dropFirst_1`, by arity, as the call
    /// lowering names a one-argument `dropFirst`.)
    @track_caller
    public func dropFirst(_ k: Int) -> [Element] {
        if k < 0 {
            fatalError("Can't drop a negative number of elements")
        }
        var it = makeIterator()
        var dropped = 0
        while dropped < k {
            guard let _ = it.next() else {
                return []
            }
            dropped += 1
        }
        var result: [Element] = []
        result.append(contentsOf: it)
        return result
    }

    /// Every element but the last (the receiver's hook, `ts_all_but_last()`).
    public func dropLast() -> [Element] {
        ts_all_but_last()
    }

    /// Every element but the last `k` (`ts_dropLast_1`, by arity).
    @track_caller
    public func dropLast(_ k: Int) -> [Element] {
        if k < 0 {
            fatalError("Can't drop a negative number of elements")
        }
        var result = Array(self)
        result.removeLast(k < result.count ? k : result.count)
        return result
    }
}
