public struct Box<T> {
    public struct Slot {
        public var value: T
        public init(value: T) { self.value = value }
    }
    public var slots: [Slot]
    public init() { slots = [] }
    public mutating func put(_ v: T) { slots.append(Slot(value: v)) }
}

// constrained extensions, used by GraphicsApp (#304)
extension Box where T == Int {
    public func total() -> Int {
        var s = 0
        for slot in borrow slots { s += slot.value }
        return s
    }
}

extension Box<String> {
    public func joined() -> String {
        var out = ""
        for slot in borrow slots { out += slot.value }
        return out
    }
}
