// error: `k` is already a borrow (an element of a Rust collection): lend the value it refers to, `borrow k.pointee`
// not-error: Borrow<&
import std.collections.HashMap

var m = HashMap<String, Int>()
m.insert("a", 1)
let names: std.vec.Vec<String> = std.vec.Vec.new()
for k in names.iter() {
    print(m.get(borrow k))
}
