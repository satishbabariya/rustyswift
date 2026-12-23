// A struct whose private (or fileprivate) stored properties all have defaults: its implicit `init()` is usable
// from another file even though the properties are not.
struct Engine {
    private var tables: [String: [Int]] = [:]
    private var log: [String] = []
    var name = "db"

    mutating func create(_ t: String) {
        tables[t] = []
        log.append("create \(t)")
    }

    mutating func insert(_ t: String, _ v: Int) {
        tables[t, default: []].append(v)
        log.append("insert \(t) \(v)")
    }

    func sum(_ t: String) -> Int { tables[t, default: []].reduce(0, +) }
    var history: [String] { log }
}

// (and so with `fileprivate` stored properties)
struct Tally {
    fileprivate var counts: [String: Int] = [:]
    private(set) var total = 0
    mutating func add(_ k: String) { counts[k, default: 0] += 1; total += 1 }
    func count(_ k: String) -> Int { counts[k] ?? 0 }
}
