import std.collections

/// The store: an ordered map of values, transactions as a stack of saved maps, per-key read
/// counts in a hash map and a bounded log of recent writes.
struct Store {
    private(set) var data = BTreeMap<String, Value>()
    private var saved: [BTreeMap<String, Value>] = []
    private var reads = HashMap<String, Int>()
    private(set) var recent = VecDeque<String>()
    let historyLimit: Int

    init(historyLimit: Int) {
        self.historyLimit = historyLimit
    }

    var depth: Int { saved.count }

    mutating func get(_ key: String) throws(StoreError) -> Value {
        guard let v = data.get(borrow key) else { throw StoreError.missing(key) }
        let n = reads.get(borrow key).copied().unwrap_or(0)
        reads.insert(key, n + 1)
        return v.clone()
    }

    mutating func set(_ key: String, _ value: Value) {
        data.insert(key.clone(), value)
        log("set \(key)")
    }

    mutating func delete(_ key: String) throws(StoreError) {
        guard data.remove(borrow key) != nil else { throw StoreError.missing(key) }
        log("del \(key)")
    }

    mutating func increment(_ key: String, by delta: Int) throws(StoreError) -> Value {
        let current = data.get(borrow key).cloned().unwrap_or(Value.int(0))
        let next: Value
        switch current {
        case .int(let n): next = .int(n + delta)
        case .decimal(let d): next = .decimal(d + Double(delta))
        case .text: throw StoreError.notANumber(key: key, kind: current.kind)
        }
        data.insert(key.clone(), next.clone())
        log("incr \(key)")
        return next
    }

    /// Keys in `lo...hi`, in order: a `BTreeMap` range scan.
    func range(_ lo: String, _ hi: String) -> [(String, Value)] {
        var out: [(String, Value)] = []
        for (k, v) in data.range(lo...hi) {
            out.append((k.clone(), v.clone()))
        }
        return out
    }

    func withPrefix(_ prefix: String) -> [(String, Value)] {
        var out: [(String, Value)] = []
        for (k, v) in data.range(prefix.clone()...) {
            if !k.hasPrefix(prefix) { break }
            out.append((k.clone(), v.clone()))
        }
        return out
    }

    mutating func begin() {
        saved.append(data.clone())
    }

    mutating func commit() throws(StoreError) {
        guard saved.popLast() != nil else { throw StoreError.noTransaction }
    }

    mutating func rollback() throws(StoreError) {
        guard let before = saved.popLast() else { throw StoreError.noTransaction }
        data = before
        log("rollback")
    }

    /// The most read keys, most first, ties by name.
    func mostRead(_ n: Int) -> [(String, Int)] {
        var all: [(String, Int)] = []
        for (k, c) in reads.iter() {
            all.append((k.clone(), c.clone()))
        }
        all.sort { $0.1 > $1.1 || ($0.1 == $1.1 && $0.0 < $1.0) }
        return Array(all.prefix(n))
    }

    private mutating func log(_ entry: String) {
        recent.push_back(entry)
        while Int(recent.len()) > historyLimit {
            recent.pop_front()
        }
    }
}
