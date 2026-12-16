// Ownership: `copy` (valid Swift 5.9+) iterates a copy of a collection that is used again.
// A tiny build system: targets with dependencies are built level by level, every target of a
// level concurrently in a throwing task group. A failing target stops the build after its
// level. Each level's output is sorted, so the log is the same whatever finishes first.
struct Target {
    let name: String
    let deps: [String]
    let fails: Bool
}

enum BuildError: Error, CustomStringConvertible {
    case compileFailed(String)
    case cycle([String])

    var description: String {
        switch self {
        case .compileFailed(let t): return "compile failed: \(t)"
        case .cycle(let ts): return "dependency cycle among \(ts)"
        }
    }
}

func levels(_ targets: [Target]) throws -> [[String]] {
    var remaining: [String: [String]] = [:]
    for t in targets {
        remaining[t.name] = t.deps
    }
    var done: Set<String> = []
    var out: [[String]] = []
    while !remaining.isEmpty {
        var ready: [String] = []
        for (name, deps) in copy remaining where deps.allSatisfy({ done.contains($0) }) {
            ready.append(name)
        }
        if ready.isEmpty {
            throw BuildError.cycle(remaining.keys.sorted())
        }
        ready.sort()
        for name in copy ready {
            remaining[name] = nil
            done.insert(name)
        }
        out.append(ready)
    }
    return out
}

func compile(_ name: String, fails: Bool) async throws -> String {
    for _ in 0..<name.count % 3 {
        await Task.yield()
    }
    if fails { throw BuildError.compileFailed(name) }
    return "\(name).o"
}

func build(_ targets: [Target]) async -> [String] {
    var log: [String] = []
    do {
        var failing: Set<String> = []
        for t in copy targets where t.fails {
            failing.insert(t.name)
        }
        for (i, level) in try levels(targets).enumerated() {
            let objects = try await withThrowingTaskGroup(of: String.self) { group in
                for name in level {
                    let fails = failing.contains(name)
                    group.addTask { try await compile(name, fails: fails) }
                }
                var built: [String] = []
                for try await o in group {
                    built.append(o)
                }
                return built.sorted()
            }
            log.append("level \(i): \(objects.joined(separator: " "))")
        }
        log.append("build succeeded")
    } catch {
        log.append("build failed: \(error)")
    }
    return log
}

let project = [
    Target(name: "app", deps: ["net", "ui"], fails: false),
    Target(name: "net", deps: ["core"], fails: false),
    Target(name: "ui", deps: ["core", "gfx"], fails: false),
    Target(name: "core", deps: [], fails: false),
    Target(name: "gfx", deps: [], fails: false),
]
for line in await build(project) {
    print(line)
}

let broken = [
    Target(name: "app", deps: ["lib"], fails: false),
    Target(name: "lib", deps: ["base"], fails: true),
    Target(name: "base", deps: [], fails: false),
]
for line in await build(broken) {
    print(line)
}

let cyclic = [
    Target(name: "a", deps: ["b"], fails: false),
    Target(name: "b", deps: ["c"], fails: false),
    Target(name: "c", deps: ["a"], fails: false),
    Target(name: "d", deps: [], fails: false),
]
for line in await build(cyclic) {
    print(line)
}
