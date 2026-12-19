// A value that is not a `String` is lent to a Rust function or method too, when rustc finds it
// takes a reference: a `PathBuf` (`HashSet.contains`, `HashMap.get`), a `[UInt8]` or a
// `Vec<UInt8>` (`std.str.from_utf8`, `String.from_utf8_lossy`), a Swift Array as a `&[T]`
// (`extend_from_slice`), a struct or class of the program (`std.mem.size_of_val`,
// `HashSet.contains`), a number (`HashMap<Int, String>.get(1)`); a callee that takes the value
// keeps it by value (#427)
import std.path.PathBuf
import std.collections.HashMap
import std.collections.HashSet

struct Point: Hashable {
    var x: Int
    var y: Int
}
final class Node {
    var name: String
    init(_ n: String) { name = n }
}

// paths
let tmp = PathBuf.from("/tmp")
var seen: HashSet<PathBuf> = HashSet.new()
seen.insert(tmp.clone())
print(seen.contains(tmp), seen.contains(PathBuf.from("/var")))
var sizes: HashMap<PathBuf, Int> = HashMap.new()
sizes.insert(PathBuf.from("/a"), 1)
let a = PathBuf.from("/a")
print(sizes.get(a), sizes.contains_key(a), tmp.join("x").starts_with(tmp))

// bytes
let bytes: [UInt8] = [104, 105]
print(String.from_utf8_lossy(bytes), std.str.from_utf8(bytes))
var raw = std.vec.Vec<UInt8>.new()
raw.push(65)
print(std.str.from_utf8(raw))

// a Swift Array as a slice
var out = std.vec.Vec<Int>.new()
let xs = [1, 2, 3]
out.extend_from_slice(xs)
out.extend_from_slice(xs)
print(out.len(), out.contains(3))

// values of the program's types, by path and by name
let p = Point(x: 1, y: 2)
var points: HashSet<Point> = HashSet.new()
points.insert(p)
print(points.contains(p), points.contains(Point(x: 0, y: 0)))
let node = Node("n")
print(std.mem.size_of_val(p) == 16, std.mem.size_of_val(node) > 0)

// numbers
var byId: HashMap<Int, String> = HashMap.new()
byId.insert(1, "one")
let two = 2
print(byId.get(1), byId.get(two), byId.contains_key(1))

// still usable afterwards
print(tmp, a, bytes, xs, p, node.name)
