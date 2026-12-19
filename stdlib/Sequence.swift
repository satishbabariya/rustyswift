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
