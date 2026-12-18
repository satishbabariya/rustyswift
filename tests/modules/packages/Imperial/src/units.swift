public struct Length {
    public let value: Int
    public init(value: Int) { self.value = value }
    public func describe() -> String { "\(value) in" }
}

public func convert(_ x: Int) -> Int { x * 39 }

public let unitName = "imperial"
public let scale = "twelfths"
public let counter = 7
