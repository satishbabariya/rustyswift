// A `String` passed to a Rust function called by its path (`std.path.Path.new(name)`, which
// takes `&S` with `S: AsRef<OsStr>`) is lent when rustc wants a borrow; so is a stored property,
// a call result or a `HashMap` key, while a callee that takes a `String` keeps it by value (#427)
import std.collections.HashMap
struct Config {
    var dir: String
    var sep: String
    var key: String
}
final class Holder {
    var pattern: String
    init(_ p: String) { pattern = p }
}
let cfg = Config(dir: "/", sep: ",", key: "b")
let root = "/"
// a crate function by its path: variables, stored properties, call results
print(std.path.Path.new(root).is_dir(), std.path.Path.new(cfg.dir).has_root())
print(std.ffi.OsStr.new(root).len(), std.ffi.OsStr.new(cfg.key).is_empty())
func home() -> String { "/" }
print(std.path.Path.new(home()).is_absolute())
// str pattern methods with stored properties
let line = "a,b,c"
let h = Holder("b")
print(line.split(cfg.sep).map { String($0) }, line.find(h.pattern), line.replace(cfg.sep, h.pattern))
print(line.starts_with(cfg.key), line.contains(h.pattern))
// HashMap with a String key
var counts: HashMap<String, Int> = HashMap.new()
counts.insert(cfg.key, 2)
counts.insert(root, 1)
print(counts.get(cfg.key), counts.get(root), counts.get(h.pattern), counts.contains_key(cfg.sep))
// callees that take a String keep it by value
var names: [String] = []
names.push(root)
names.push(cfg.key)
var v = std.vec.Vec<String>.new()
v.push(h.pattern)
print(names, v, std.cmp.max(root, cfg.key))
// still usable afterwards
print(root, cfg.dir, cfg.sep, h.pattern)
