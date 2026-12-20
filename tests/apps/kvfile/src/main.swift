import std.env
import std.fs
import std.process

/// Runs one command, its words taken from the front of `words`.
func run(_ store: inout Store, _ words: inout [String]) throws(StoreError) -> String? {
    let cmd = words.removeFirst()
    switch cmd {
    case "set":
        let pair = words.removeFirst().split(separator: "=", maxSplits: 1).map { String($0) }
        store.set(pair[0], pair.count > 1 ? pair[1] : "")
        return nil
    case "get":
        let key = words.removeFirst()
        return "\(key) = \(try store.get(key))"
    case "del":
        try store.delete(words.removeFirst())
        return nil
    case "incr":
        let key = words.removeFirst()
        return "\(key) -> \(try store.increment(key))"
    case "list":
        return "keys: \(store.keys(prefix: "").joined(separator: ", "))"
    default:
        return "unknown command '\(cmd)'"
    }
}

/// Runs every command, reporting each failure and going on with the next.
func session(_ store: inout Store, _ commands: [String]) {
    var words = commands
    while !words.isEmpty {
        do {
            if let out = try run(&store, &words) {
                print(out)
            }
        } catch {
            print("error: \(error)")
        }
    }
}

let dir = env.temp_dir().join("kvfile-\(process.id())")
try fs.create_dir_all(borrow dir)
let file = dir.join("store.kv")

// session 1: the commands on the command line, saved
var store = try Store.open(file)
print("opened, \(store.entries.len()) entries")
session(&store, env.args().skip(1).collect())
try store.save()
print("saved, dirty: \(store.dirty)")
let counts = store.ops.iter().map { "\($0.0) \($0.1)" }.sorted()
print("ops: \(counts.joined(separator: ", "))")

// session 2: the file read back
var again = try Store.open(file)
print("reopened, \(again.entries.len()) entries")
session(&again, ["set", "motto=a=b\\c", "incr", "visits", "get", "lang", "incr", "lang", "get", "nope", "frobnicate"])
try again.save()
print("on disk:")
for line in (try fs.read_to_string(borrow file)).lines() {
    print("  \(line)")
}
var third = try Store.open(file)
print("motto round-trips: \(try third.get("motto") == "a=b\\c")")

// a damaged file
try fs.write(borrow file, "# kvfile\nok=1\nbroken line\n")
do {
    _ = try Store.open(file)
} catch {
    print("error: \(error)")
}
try fs.write(borrow file, "bad=\\q\n")
do {
    _ = try Store.open(file)
} catch {
    print("error: \(error)")
}

try fs.remove_dir_all(borrow dir)
print("cleaned up: \(!dir.exists())")
