struct Target {
    let name: String
    let deps: [String]
    /// build cost in seconds
    let cost: Int
    var changed: Bool
}

enum ManifestError: Error, CustomStringConvertible {
    case syntax(line: Int, String)
    case duplicate(String)
    case unknownDependency(target: String, dep: String)

    var description: String {
        switch self {
        case .syntax(let line, let msg): return "line \(line): \(msg)"
        case .duplicate(let name): return "target \(name) is declared twice"
        case .unknownDependency(let target, let dep): return "\(target) depends on unknown target \(dep)"
        }
    }
}

/// Parses lines of the form `name (cost) [*]: dep dep ...`; `#` starts a comment, `*` marks a
/// target whose sources changed.
func parseManifest(_ text: String) throws(ManifestError) -> [Target] {
    var targets: [Target] = []
    var names: Set<String> = []
    var lineNo = 0
    for raw in text.split(separator: "\n", omittingEmptySubsequences: false) {
        lineNo += 1
        var line = String(raw)
        if let hash = line.firstIndex(of: "#") {
            line = String(line[..<hash])
        }
        line = trim(line)
        if line.isEmpty { continue }
        let halves = line.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
        if halves.count != 2 { throw ManifestError.syntax(line: lineNo, "expected `:`") }
        var head = halves[0].split(separator: " ").map { String($0) }
        var changed = false
        if head.last == "*" {
            changed = true
            head.removeLast()
        }
        if head.count != 2 { throw ManifestError.syntax(line: lineNo, "expected `name (cost)`") }
        let costText = head[1]
        guard costText.hasPrefix("("), costText.hasSuffix(")"),
              let cost = Int(String(costText.dropFirst().dropLast())) else {
            throw ManifestError.syntax(line: lineNo, "bad cost \(costText)")
        }
        let name = head[0]
        if names.contains(name) { throw ManifestError.duplicate(name) }
        names.insert(copy name)
        let deps = halves[1].split(separator: " ").map { String($0) }
        targets.append(Target(name: name, deps: deps, cost: cost, changed: changed))
    }
    for t in borrow targets {
        for d in borrow t.deps {
            if !names.contains(d) { throw ManifestError.unknownDependency(target: copy t.name, dep: copy d) }
        }
    }
    return targets
}

/// Drops leading and trailing spaces and tabs.
func trim(_ s: String) -> String {
    var chars = Array(s)
    while let f = chars.first, f == " " || f == "\t" { chars.removeFirst() }
    while let l = chars.last, l == " " || l == "\t" { chars.removeLast() }
    return String(chars)
}
