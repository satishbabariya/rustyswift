import std.env

enum UsageError: Error, CustomStringConvertible {
    case missingPattern
    case unknownFlag(String)

    var description: String {
        switch self {
        case .missingPattern: return "usage: textgrep [-i] [-n] [-c] [-v] pattern [file|-]..."
        case .unknownFlag(let f): return "unknown flag \(f)"
        }
    }
}

struct Options {
    var ignoreCase = false
    var lineNumbers = false
    var counts = false
    var invert = false
    var pattern = ""
    var inputs: [String] = []

    /// Parses `args` (without the program name).
    static func parse(_ args: [String]) throws -> Options {
        var o = Options()
        var rest: [String] = []
        for a in args {
            if a.hasPrefix("-") && a.count > 1 && rest.isEmpty {
                for flag in a.dropFirst() {
                    switch flag {
                    case "i": o.ignoreCase = true
                    case "n": o.lineNumbers = true
                    case "c": o.counts = true
                    case "v": o.invert = true
                    default: throw UsageError.unknownFlag("-\(flag)")
                    }
                }
            } else {
                rest.append(a)
            }
        }
        guard let first = rest.first else { throw UsageError.missingPattern }
        o.pattern = o.ignoreCase ? first.lowercased() : first
        o.inputs = Array(rest.dropFirst())
        if o.inputs.isEmpty { o.inputs = ["-"] }
        return o
    }

    static func fromEnvironment() throws -> Options {
        let args: [String] = env.args().skip(1).collect()
        return try parse(args)
    }
}
