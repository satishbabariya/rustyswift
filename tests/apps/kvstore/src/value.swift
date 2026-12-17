/// A stored value: integers, decimals and text, as a script writes them.
enum Value: Equatable, CustomStringConvertible {
    case int(Int)
    case decimal(Double)
    case text(String)

    /// `12` is an int, `3.5` a decimal, `"flower tea"` (quoted) or anything else text.
    init(parsing word: String) {
        if let n = Int(word) {
            self = .int(n)
        } else if let d = Double(word) {
            self = .decimal(d)
        } else if word.hasPrefix("\"") && word.hasSuffix("\"") && word.count >= 2 {
            self = .text(String(word.dropFirst().dropLast()))
        } else {
            self = .text(word)
        }
    }

    var description: String {
        switch self {
        case .int(let n): return "\(n)"
        case .decimal(let d): return "\(d, format: ".2")"
        case .text(let s): return "\"\(s)\""
        }
    }

    var kind: String {
        switch self {
        case .int: return "int"
        case .decimal: return "decimal"
        case .text: return "text"
        }
    }

    var number: Double? {
        switch self {
        case .int(let n): return Double(n)
        case .decimal(let d): return d
        case .text: return nil
        }
    }
}

enum StoreError: Error, CustomStringConvertible {
    case missing(String)
    case notANumber(key: String, kind: String)
    case noTransaction
    case usage(String)

    var description: String {
        switch self {
        case .missing(let k): return "no key `\(k)`"
        case .notANumber(let k, let kind): return "`\(k)` holds \(kind), not a number"
        case .noTransaction: return "no transaction is open"
        case .usage(let u): return "usage: \(u)"
        }
    }
}
