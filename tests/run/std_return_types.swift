// The common std calls have known return types (`lower/rust_types.rs`): `try cmd.output()` is an
// `Output`, so `out.status` reads its field with no annotation; `map.entry(k).or_insert(v)`,
// `map.get(k)` and `for (k, v) in map.iter()` give the map's value type, so a labeled tuple used
// as a type argument keeps its labels. An element of a Rust collection, already a reference, is
// passed on as it is to a Rust function that takes one (`waiting.get(d)`).
import std.collections.HashMap
import std.collections.BTreeMap
import std.process.Command

var byExt = HashMap<String, (count: Int, bytes: Int)>()
for (ext, size) in [("a", 1), ("b", 2), ("a", 5)] {
    let e = byExt.entry(ext).or_insert((count: 0, bytes: 0))
    e.count += 1
    e.bytes += size
}
var rows: [String] = []
for (k, v) in byExt.iter() {
    rows.append("\(k) \(v.count) \(v.bytes)")
}
print(rows.sorted())
var m = BTreeMap<String, (name: String, n: Int)>()
m.insert("x", (name: "ex", n: 3))
if let v = m.get("x") {
    print(v.name, v.n)
}
for v in m.values() {
    print(v.name)
}

var cmd = Command.new("echo")
cmd.arg("hi")
let out = try cmd.output()
print(out.status.success(), String.from_utf8_lossy(borrow out.stdout).trim_end())
let out2 = try Command.new("echo").arg("x").output()
print(out2.stdout.len())

var waiting = BTreeMap<String, Int>()
waiting.insert("a", 1)
let names: std.vec.Vec<String> = std.vec.Vec.from(["a".to_string()])
for d in names.iter() {
    print(waiting.get(d), waiting.contains_key(d))
    let left = waiting.get_mut(d).unwrap()
    left.pointee += 1
}
print(waiting)
