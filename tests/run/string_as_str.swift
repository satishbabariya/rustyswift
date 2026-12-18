// A `String` passed where a Rust function or method takes `&str`, `&String` or a pattern is
// lent to it, so `s.split(sep)` and `out.push_str(name)` need no `borrow` (#427).
import std.collections.HashMap
let csv = "a;b;;c"
let sep = ";"
// pattern methods take a String variable as it is
print(csv.split(sep).map { String($0) })
print(csv.find(sep), csv.rfind(sep), csv.starts_with(sep), csv.ends_with("c"))
let parts = csv.split_once(sep)!
print(parts)
let from = "b"
let to = "B"
print(csv.replace(from, to), csv.replacen(sep, "|", 2))
print("xxaxx".trim_start_matches(String("x")))
print(csv.strip_prefix(String("a"))!)
print(csv.matches(sep).count())
// computed strings and interpolations
let n = 2
print(csv.split("\(sep)").count(), csv.contains(sep))
// `&str` methods and functions (rustc decides)
var out = String.new()
out.push_str(from)
out.push_str("\(n)")
out.insert_str(0, to)
print(out, out.eq_ignore_ascii_case("bb2"))
var m: HashMap<String, Int> = HashMap.new()
m.insert(from, 1)
print(m.get(from), m.contains_key(to))
print(Int.from_str_radix(String("ff"), 16))
// still usable afterwards
print(sep, from, to)
func label(_ s: String) -> String { s + "!" }
print(csv.split(label(sep)).count())
