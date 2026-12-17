import std.env
import std.fs
import std.process
import std.collections.HashMap

struct Options {
    var script = ""
    var history = 8
    var width = 8
}

/// `--script <file> --history <n> --width <n>`, from `std.env.args()`.
func parseOptions(_ args: [String]) throws(StoreError) -> Options {
    var o = Options()
    var i = 0
    while i < args.count {
        let flag = args[i]
        guard i + 1 < args.count else { throw StoreError.usage("\(flag) needs a value") }
        let value = args[i + 1]
        switch flag {
        case "--script": o.script = value
        case "--history":
            guard let n = Int(value), n > 0 else { throw StoreError.usage("--history takes a positive number") }
            o.history = n
        case "--width":
            guard let n = Int(value) else { throw StoreError.usage("--width takes a number") }
            o.width = n
        default: throw StoreError.usage("unknown option \(flag)")
        }
        i += 2
    }
    if o.script.isEmpty { throw StoreError.usage("kvstore --script <file>") }
    return o
}

/// Splits a command line into words, keeping a "quoted phrase" as one word.
func words(_ line: String) -> [String] {
    var out: [String] = []
    var current = ""
    var quoted = false
    for c in line {
        if c == "\"" {
            quoted.toggle()
            current.append(c)
        } else if c == " " && !quoted {
            if !current.isEmpty { out.append(current) }
            current = ""
        } else {
            current.append(c)
        }
    }
    if !current.isEmpty { out.append(current) }
    return out
}

func show(_ rows: [(String, Value)], width: Int) {
    for (k, v) in rows {
        print("  \(k, format: "<width$") \(v)")
    }
}

func run(_ store: inout Store, _ w: [String], width: Int) throws(StoreError) {
    switch (w[0], w.count) {
    case ("set", 3): store.set(w[1], Value(parsing: w[2]))
    case ("get", 2): print("  \(w[1]) = \(try store.get(w[1]))")
    case ("del", 2): try store.delete(w[1])
    case ("incr", 2), ("incr", 3):
        let by = w.count == 3 ? Int(w[2]) ?? 1 : 1
        print("  \(w[1]) = \(try store.increment(w[1], by: by))")
    case ("list", 1): show(Array(store.data.iter().map { (String($0.0), $0.1.clone()) }), width: width)
    case ("range", 3): show(store.range(w[1], w[2]), width: width)
    case ("prefix", 2): show(store.withPrefix(w[1]), width: width)
    case ("count", 1): print("  \(store.data.len()) keys")
    case ("begin", 1):
        store.begin()
        print("  transaction \(store.depth) open")
    case ("commit", 1):
        try store.commit()
        print("  committed, depth \(store.depth)")
    case ("rollback", 1):
        try store.rollback()
        print("  rolled back, depth \(store.depth)")
    case ("stats", 1): printStats(store)
    case ("history", 1):
        for (i, entry) in store.recent.iter().enumerate() {
            print("  \(i + 1). \(entry)")
        }
    case ("top", 2):
        for (k, n) in store.mostRead(Int(w[1]) ?? 3) {
            print("  \(k, format: "<width$") \(n) reads")
        }
    default: throw StoreError.usage("unknown command `\(w.joined(separator: " "))`")
    }
}

func printStats(_ store: Store) {
    var byKind = HashMap<String, Int>()
    var numbers: [Double] = []
    for v in store.data.values() {
        let n = byKind.get(borrow v.kind).copied().unwrap_or(0)
        byKind.insert(v.kind, n + 1)
        if let x = v.number { numbers.append(x) }
    }
    var kinds: [String] = byKind.keys().map { String($0) }
    kinds.sort()
    for k in kinds {
        print("  \(k, format: "<8")\(byKind[borrow k], format: ">4")")
    }
    let total = numbers.reduce(0, +)
    let mean = numbers.isEmpty ? 0 : total / Double(numbers.count)
    print("  sum  \(total, format: ">10.3")")
    print("  mean \(mean, format: ">10.3")")
    print("  max  \(numbers.max() ?? 0, format: "+.1e")")
}

let args: [String] = env.args().skip(1).collect()
let options: Options
do {
    options = try parseOptions(args)
} catch {
    print(error)
    process.exit(Int32(2))
}

let script = fs.read_to_string(options.script).expect("the script can be read")
var store = Store(historyLimit: options.history)
let width = options.width
let prefix = env.var("KVSTORE_PROMPT").unwrap_or("> ".to_string())
var failures = 0
for raw in script.lines() {
    let line = raw.trim()
    if line.isEmpty { continue }
    if line.starts_with("#") {
        print(line)
        continue
    }
    print("\(prefix)\(line)")
    do {
        try run(&store, words(String(line)), width: width)
    } catch {
        failures += 1
        print("  error: \(error)")
    }
}
print("\(failures) command(s) failed; \(store.data.len()) keys at the end")
