struct LogEntry {
    enum Level: String, CaseIterable, Comparable {
        case debug, info, warning, error
        static func < (a: Level, b: Level) -> Bool { allCases.firstIndex(of: a)! < allCases.firstIndex(of: b)! }
    }
    let time: Int
    let level: Level
    let service: String
    let message: String
    init?(line: String) {
        let parts = line.split(separator: " ", maxSplits: 3).map(String.init)
        guard parts.count == 4, let t = Int(parts[0]), let lv = Level(rawValue: parts[1].lowercased()) else { return nil }
        time = t; level = lv; service = parts[2].filter { $0 != "[" && $0 != "]" }; message = parts[3]
    }
}
protocol Summarizable { var summaryKey: String { get } }
extension Summarizable { func summary() -> String { "<\(summaryKey)>" } }
extension LogEntry: Summarizable { var summaryKey: String { "\(service):\(level.rawValue)" } }
let raw = """
10 INFO [api] started
12 DEBUG [db] connect pool=4
15 WARNING [api] slow request /users 812ms
bad line here
20 ERROR [db] timeout after 3 retries
21 error [api] upstream failed
30 info [worker] job 42 done
"""
let entries = raw.split(separator: "\n").compactMap { LogEntry(line: String($0)) }
print("parsed", entries.count, "of", raw.split(separator: "\n").count)
let bySvc = Dictionary(grouping: entries, by: { $0.service })
for svc in bySvc.keys.sorted() {
    let es = bySvc[svc]!
    let worst = es.map(\.level).max()!
    print(String(svc, format: ".<8"), es.count, worst)
}
let severe = entries.filter { $0.level >= .warning }.sorted { ($0.level, $1.time) > ($1.level, $0.time) }
for e in severe { print(e.time, e.level.rawValue.uppercased(), e.summary(), e.message.prefix(12)) }
let words = Set(entries.flatMap { $0.message.split(separator: " ").map { $0.lowercased() } })
print(words.intersection(["timeout", "done", "missing"]).sorted())
let counts = entries.reduce(into: [LogEntry.Level: Int]()) { $0[$1.level, default: 0] += 1 }
print(LogEntry.Level.allCases.map { "\($0)=\(counts[$0] ?? 0)" }.joined(separator: ","))
let durations = entries.compactMap { e -> Int? in
    guard let w = e.message.split(separator: " ").first(where: { $0.hasSuffix("ms") }) else { return nil }
    return Int(w.dropLast(2))
}
print(durations)
