import std.collections.BTreeMap
import std.collections.HashMap
import std.fs
import std.io
import std.io.BufRead
import std.io.Write
import std.path.PathBuf

enum StoreError: Error, CustomStringConvertible {
    case io(String)
    case corrupt(line: Int, reason: String)
    case missing(String)
    case notANumber(String)

    init(_ e: std.io.Error) {
        self = .io("\(e.kind())")
    }

    var description: String {
        switch self {
        case .io(let kind): return "I/O error: \(kind)"
        case .corrupt(let line, let reason): return "corrupt store, line \(line): \(reason)"
        case .missing(let key): return "no key '\(key)'"
        case .notANumber(let key): return "'\(key)' is not a number"
        }
    }
}

/// The entries in key order, the file they live in, and how often each operation ran.
struct Store {
    let path: PathBuf
    private(set) var entries = BTreeMap<String, String>()
    private(set) var ops = HashMap<String, Int>()
    private(set) var dirty = false

    /// Opens the store at `path`: empty when the file does not exist yet.
    static func open(_ path: PathBuf) throws(StoreError) -> Store {
        var store = Store(path: path)
        if !store.path.exists() {
            return store
        }
        let reader = io.BufReader.new(try fs.File.open(borrow store.path))
        for (i, line) in reader.lines().enumerated() {
            let text = try line
            if text.isEmpty || text.hasPrefix("#") {
                continue
            }
            let (k, v) = try Codec.decode(text, line: i + 1)
            store.entries.insert(k, v)
        }
        return store
    }

    private mutating func count(_ op: String) {
        ops.entry(op).or_insert(0) += 1
    }

    mutating func get(_ key: String) throws(StoreError) -> String {
        count("get")
        guard let v = entries.get(borrow key) else { throw StoreError.missing(key) }
        return copy v
    }

    mutating func set(_ key: String, _ value: String) {
        count("set")
        entries.insert(key, value)
        dirty = true
    }

    mutating func delete(_ key: String) throws(StoreError) {
        count("del")
        guard entries.remove(borrow key) != nil else { throw StoreError.missing(key) }
        dirty = true
    }

    mutating func increment(_ key: String) throws(StoreError) -> Int {
        count("incr")
        let current = entries.get(borrow key).cloned().unwrap_or("0")
        guard let n = Int(current) else { throw StoreError.notANumber(key) }
        entries.insert(key, String(n + 1))
        dirty = true
        return n + 1
    }

    /// The keys starting with `prefix`, in order.
    func keys(prefix: String) -> [String] {
        var out: [String] = []
        for (k, _) in entries.iter() {
            if k.hasPrefix(prefix) {
                out.append(copy k)
            }
        }
        return out
    }

    /// Writes every entry to `w`.
    func write<W: io.Write>(to w: inout W) throws(StoreError) {
        try w.write_all("# kvfile \(entries.len()) entries\n".as_bytes())
        for (k, v) in entries.iter() {
            try w.write_all(Codec.encode(k, v).as_bytes())
        }
    }

    /// Saves to a temporary file next to the store's, then renames it over the store's file, so a
    /// failed save leaves the old file whole.
    mutating func save() throws(StoreError) {
        let tmp = path.with_extension("tmp")
        var w = io.BufWriter.new(try fs.File.create(borrow tmp))
        try write(to: &w)
        try w.flush()
        try fs.rename(borrow tmp, borrow path)
        dirty = false
    }
}
