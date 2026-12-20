public struct Counter {
    public var count: Int
    public mutating func bump() { count += 1 }
}
