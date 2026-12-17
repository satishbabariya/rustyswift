import std.io

/// Every failure of the tool. A std I/O error converts through `init(_:)`, so `try` on a std
/// call works in a `throws(AppError)` function.
enum AppError: Error, CustomStringConvertible {
    case io(kind: String, message: String)
    case parse(file: String, line: Int, reason: String)
    case usage(String)

    init(_ e: std.io.Error) {
        self = .io(kind: "\(e.kind())", message: e.to_string())
    }

    var description: String {
        switch self {
        case .io(let kind, let message): return "I/O error (\(kind)): \(message)"
        case .parse(let file, let line, let reason): return "\(file):\(line): \(reason)"
        case .usage(let text): return "usage: \(text)"
        }
    }
}
