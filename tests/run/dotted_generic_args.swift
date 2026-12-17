// Generic arguments after a dotted path in an expression (#442)
import std.sync.mpsc

enum Outer {
    struct Pair<T> {
        var a: T
        var b: T
    }
}

var counts = std.collections.BTreeMap<String, Int>()
counts.insert("b", 2)
counts.insert("a", 1)
for (k, v) in counts.iter() {
    print(k, v)
}
var plain: std.collections.BTreeSet<Int> = std.collections.BTreeSet()
plain.insert(3)
var q = std.collections.VecDeque<String>.new()
q.push_back("x")
let (tx, rx) = std.sync.mpsc.channel<Int>()
tx.send(3).unwrap()
let (tx2, rx2) = mpsc.channel<String>()
tx2.send("hi").unwrap()
let d = Swift.Dictionary<String, Int>()
let p = Outer.Pair<Int>(a: 1, b: 2)
print(plain.len(), q.len(), rx.recv().unwrap(), rx2.recv().unwrap(), d.count, p.a + p.b)
// `<` after a member is still a comparison
struct S { var x: Int }
let s = S(x: 1)
let t = S(x: 2)
print(s.x < t.x, s.x > t.x)
