// `LosslessStringConvertible.swift`: Swift's `LosslessStringConvertible`, a type that can be
// made back from its textual representation. A type of the program's own conforms through its
// failable `init?(_ description: String)`, which generic code calls as `T(text)`.

/// A type that can be represented as a string in a lossless, unambiguous way.
public protocol LosslessStringConvertible: CustomStringConvertible {
    /// Instantiates an instance of the conforming type from a string representation.
    init?(_ description: String)
}

// the standard types parse their text as their failable `init?(_:)` does
extension Int: LosslessStringConvertible {
    public init?(_ description: String) {
        guard let v = Int(description) else { return nil }
        self = v
    }
}

extension Double: LosslessStringConvertible {
    public init?(_ description: String) {
        guard let v = Double(description) else { return nil }
        self = v
    }
}

extension Bool: LosslessStringConvertible {
    public init?(_ description: String) {
        guard let v = Bool(description) else { return nil }
        self = v
    }
}

extension String: LosslessStringConvertible {
    public init?(_ description: String) {
        self = description
    }
}
