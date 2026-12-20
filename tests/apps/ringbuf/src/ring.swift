/// A position in a ring: the offset from the oldest element, so it stays valid as the storage
/// wraps around.
struct RingIndex: Comparable, Hashable, CustomStringConvertible {
    let offset: Int

    static func < (a: RingIndex, b: RingIndex) -> Bool {
        a.offset < b.offset
    }

    var description: String { "#\(offset)" }
}

/// A fixed-capacity buffer that overwrites its oldest element when full.
struct Ring<Element> {
    private var storage: [Element?]
    private var head = 0
    private(set) var count = 0

    init(capacity: Int) {
        precondition(capacity > 0, "a ring needs room for one element")
        storage = Array(repeating: nil, count: capacity)
    }

    init<S: Sequence>(capacity: Int, _ elements: S) where S.Element == Element {
        self.init(capacity: capacity)
        for e in elements {
            push(e)
        }
    }

    var capacity: Int { storage.count }
    var isFull: Bool { count == capacity }

    private func slot(_ offset: Int) -> Int {
        (head + offset) % capacity
    }

    /// Appends `e`; when full, the oldest element is dropped and returned.
    @discardableResult
    mutating func push(_ e: Element) -> Element? {
        if isFull {
            let old = storage[head]
            storage[head] = e
            head = (head + 1) % capacity
            return old
        }
        storage[slot(count)] = e
        count += 1
        return nil
    }

    /// Removes and returns the oldest element.
    mutating func popFirst() -> Element? {
        guard count > 0 else { return nil }
        let e = storage[head]
        storage[head] = nil
        head = (head + 1) % capacity
        count -= 1
        return e
    }
}

extension Ring: RandomAccessCollection, MutableCollection {
    typealias Index = RingIndex

    var startIndex: RingIndex { RingIndex(offset: 0) }
    var endIndex: RingIndex { RingIndex(offset: count) }

    func index(after i: RingIndex) -> RingIndex { RingIndex(offset: i.offset + 1) }
    func index(before i: RingIndex) -> RingIndex { RingIndex(offset: i.offset - 1) }
    func index(_ i: RingIndex, offsetBy n: Int) -> RingIndex { RingIndex(offset: i.offset + n) }
    func distance(from a: RingIndex, to b: RingIndex) -> Int { b.offset - a.offset }

    subscript(position: RingIndex) -> Element {
        get {
            precondition(position.offset >= 0 && position.offset < count, "index out of range")
            return storage[slot(position.offset)]!
        }
        set {
            precondition(position.offset >= 0 && position.offset < count, "index out of range")
            storage[slot(position.offset)] = newValue
        }
    }
}

extension Ring {
    /// The element `n` places from the oldest, by plain offset.
    subscript(offset n: Int) -> Element {
        self[RingIndex(offset: n)]
    }

    /// The elements at the offsets `r`, as an array.
    subscript(offsets r: Range<Int>) -> [Element] {
        Array(self[RingIndex(offset: r.lowerBound)..<RingIndex(offset: r.upperBound)])
    }
}

extension Ring: CustomStringConvertible where Element: CustomStringConvertible {
    var description: String {
        "Ring(\(count)/\(capacity))[" + map { "\($0)" }.joined(separator: ", ") + "]"
    }
}

extension Ring: Equatable where Element: Equatable {
    static func == (a: Ring, b: Ring) -> Bool {
        a.elementsEqual(b)
    }
}
