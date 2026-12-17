// Ownership around std types (#427): a `borrowing Path` parameter is used as the reference it
// is; a range owns its bounds; the closure of `thread.spawn` owns what it captures; a
// `~Copyable` struct may hold values that cannot be copied (a channel's receiver, a thread's
// join handle).
import std.path
import std.thread
import std.sync
import std.sync.mpsc
import std.collections.BTreeMap

func describe(_ p: borrowing Path) -> String {
    let ext = p.extension().map { $0.to_string_lossy().to_string() } ?? "none"
    let exists = std.fs.metadata(p).is_ok()
    return "\(p.display()) ext=\(ext) exists=\(exists)"
}
let p = std.path.Path.new("data/report.txt")
print(describe(p))
print(describe(PathBuf.from("/").join("no-such-dir").as_path()))

// `lo...hi` moves its bounds: a borrowed parameter is copied into the range
func between(_ m: borrowing BTreeMap<String, Int>, _ lo: String, _ hi: String) -> [String] {
    var out: [String] = []
    for (k, _) in m.range(lo...hi) {
        out.append(k.clone())
    }
    return out
}
var m = BTreeMap<String, Int>()
for (i, k) in ["apple", "banana", "cherry", "date"].enumerated() {
    m.insert(k, i)
}
let from = "b"
print(between(m, from, "cz"), from)

// a value captured by `thread.spawn`'s closure moves into it, or is copied when it is used
// afterwards (`counter`, an `Arc`)
func spawnAll() -> Int {
    let counter = Arc.new(Mutex.new(Counter()))
    var handles: [std.thread.JoinHandle<Int>] = []
    for i in 1...4 {
        handles.append(std.thread.spawn {
            var n = counter.lock().unwrap()
            n.add(i)
            return i * 10
        })
    }
    var total = 0
    for h in handles {
        total += h.join().unwrap()
    }
    return total + counter.lock().unwrap().value()
}

struct Counter {
    var n = 0
    mutating func add(_ k: Int) { n += k }
    func value() -> Int { n }
}

print(spawnAll())

struct Inbox: ~Copyable {
    let rx: std.sync.mpsc.Receiver<String>
    var workers: [std.thread.JoinHandle<Void>] = []

    mutating func finish() -> [String] {
        while let w = workers.popLast() {
            w.join().unwrap()
        }
        var out: [String] = []
        while let s = rx.try_recv().ok() {
            out.append(s)
        }
        return out.sorted()
    }
}

func collect() -> [String] {
    let (tx, rx) = std.sync.mpsc.channel()
    var inbox = Inbox(rx: rx)
    for name in ["x", "y", "z"] {
        inbox.workers.append(std.thread.spawn {
            tx.send(name + "!").unwrap()
        })
    }
    return inbox.finish()
}
print(collect())
