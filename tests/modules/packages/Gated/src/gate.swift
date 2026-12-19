public struct Gate {
    public var name: String
    #if DEBUG
    public var checks: Int
    #endif
    #if NOT_SET
    public var never: Undefined
    #endif

    public init(name: String) {
        self.name = name
        #if DEBUG
        checks = 1
        #endif
    }

    public func describe() -> String {
        #if DEBUG
        return "\(name) (checked \(checks))"
        #else
        return name
        #endif
    }
}

#if os(Linux) || os(macOS) || os(Windows)
public func platformKnown() -> Bool { true }
#else
public func platformKnown() -> Bool { false }
#endif
