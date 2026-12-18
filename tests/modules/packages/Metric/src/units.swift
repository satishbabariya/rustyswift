public struct Length {
    public let value: Int
    public init(value: Int) { self.value = value }
    public func describe() -> String { "\(value) cm" }
}

public func convert(_ x: Int) -> Int { x * 100 }

public let unitName = "metric"
public let scale = 100
public var counter = 0
