@propertyWrapper
public struct Clamped {
    private var value: Int
    public let range: ClosedRange<Int>
    public init(wrappedValue: Int, _ range: ClosedRange<Int>) {
        self.range = range
        value = min(max(wrappedValue, range.lowerBound), range.upperBound)
    }
    public var wrappedValue: Int {
        get { value }
        set { value = min(max(newValue, range.lowerBound), range.upperBound) }
    }
    public var projectedValue: ClosedRange<Int> { range }
}

public enum Gauge {
    @Clamped(0...100) public static var level = 50
    public static func fill() { level += 30 }
}

public struct Tank {
    @Clamped(0...10) public var depth: Int = 5
    public init() {}
}

@Clamped(0...9) public var dial = 4
