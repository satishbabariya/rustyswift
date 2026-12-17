/// The files a pipeline works on, and its log. Every job of a run sees the same workspace.
public final class Workspace {
    public private(set) var files: [String: String]
    public private(set) var log: [String] = []

    public init(files: [String: String] = [:]) {
        self.files = files
    }

    public func read(_ path: String) -> String? {
        files[path]
    }

    public func write(_ path: String, _ contents: String) {
        files[path] = contents
        note("wrote \(path)")
    }

    public func exists(_ path: String) -> Bool {
        files[path] != nil
    }

    public func note(_ message: String) {
        log.append(message)
    }

    /// The paths under `prefix`, sorted.
    public func list(_ prefix: String) -> [String] {
        files.keys.filter { $0.hasPrefix(prefix) }.sorted()
    }
}

/// How a job ended.
public enum Outcome: Equatable, CustomStringConvertible {
    case success
    case skipped(String)
    case failure(String)

    public var isFailure: Bool {
        if case .failure = self { return true }
        return false
    }

    public var description: String {
        switch self {
        case .success: return "ok"
        case .skipped(let why): return "skipped (\(why))"
        case .failure(let why): return "FAILED: \(why)"
        }
    }
}
