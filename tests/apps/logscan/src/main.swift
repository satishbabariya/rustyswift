import std.env
import std.fs
import std.path
import std.io.Write

/// Every regular file under `root`, depth first, in name order (`read_dir` has no order).
func collectFiles(_ root: borrowing Path) throws(AppError) -> [PathBuf] {
    if !root.is_dir() {
        return [root.to_path_buf()]
    }
    var names: [PathBuf] = []
    for entry in try fs.read_dir(root) {
        names.append((try entry).path())
    }
    names.sort()
    var out: [PathBuf] = []
    for p in names {
        if p.is_dir() {
            out.append(contentsOf: try collectFiles(borrow p))
        } else {
            out.append(p)
        }
    }
    return out
}

func extensionOf(_ p: borrowing Path) -> String {
    guard let e = p.extension() else { return "" }
    return e.to_string_lossy().to_string()
}

let args: [String] = env.args().skip(1).collect()
if args.isEmpty {
    print(AppError.usage("logscan <file or directory>…"))
    std.process.exit(Int32(2))
}

var logs: [LogFile] = []
var requests: [Request] = []
var failures: [String] = []
for arg in args {
    do {
        for file in try collectFiles(Path.new(borrow arg)) {
            switch extensionOf(borrow file) {
            case "log": logs.append(try readLog(borrow file))
            case "csv": requests.append(contentsOf: try readRequests(borrow file))
            default: print("skip \(file.display()) (not .log or .csv)")
            }
        }
    } catch {
        failures.append("\(arg): \(error)")
    }
}

print("")
print("== files ==")
for log in logs {
    let stem = Path.new(borrow log.path).file_stem().unwrap().to_string_lossy()
    print("\(log.path): \(log.entries.count) entries, \(log.skipped) skipped, \(log.problems.count) bad (stem \(stem))")
    for p in log.problems {
        print("  \(p)")
    }
}

let entries = logs.flatMap { $0.entries }
print("")
print("== levels ==")
for level in Level.allCases {
    let n = entries.filter { $0.level == level }.count
    if n > 0 {
        print("\(level.name, format: "<6") \(n, format: ">3") \(String(repeating: "#", count: n))")
    }
}

print("")
print("== components with problems ==")
var worst: [String: Level] = [:]
for e in entries where e.level >= .warn {
    worst[e.component] = max(worst[e.component] ?? .debug, e.level)
}
for c in worst.keys.sorted() {
    let first = entries.first { $0.component == c && $0.level == worst[c]! }!
    print("\(c): \(worst[c]!.name) at \(first.time) — \(first.message)")
}

print("")
print("== latency ==")
for (path, l) in latencyByPath(requests) {
    print("\(path, format: "<10") n=\(l.count) mean=\(l.mean, format: ">7.2") p50=\(l.p50, format: ">3") max=\(l.max, format: ">3")")
}
let errorsSeen = requests.filter { $0.status >= 400 }.count
print("\(errorsSeen) of \(requests.count) requests failed")

// write a report next to the inputs, read it back, then remove it
let reportDir = PathBuf.from("out-report")
let reportPath = reportDir.join("summary.txt")
do {
    try fs.create_dir_all(borrow reportDir)
    var file = try fs.File.create(borrow reportPath)
    for log in logs {
        try file.write_all("\(log.path) \(log.entries.count)\n".as_bytes())
    }
    try file.flush()
    let back = try fs.read_to_string(borrow reportPath)
    let size = (try fs.metadata(borrow reportPath)).len()
    print("")
    print("report \(reportPath.display()): \(back.lines().count()) lines, \(size) bytes")
    try fs.remove_dir_all(borrow reportDir)
    print("report removed: \(!reportDir.exists())")
} catch {
    print("report failed: \(error)")
}

print("")
print("== failures ==")
for f in failures {
    print(f)
}
