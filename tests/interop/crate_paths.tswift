// Functions and values of crates by their paths in expressions (`serde_json.to_string(x)`,
// `std.cmp.max(a, b)`), string literals passed to Rust functions as `&str`, and the borrow a
// function taking `&T` needs.
import serde

@derive(Serialize, Deserialize)
struct Point {
    var x: Int
    var y: Int
}

let p = Point(x: 1, y: 2)
print(serde_json.to_string(borrow p).unwrap())
let q: Point = serde_json.from_str("{\"x\":3,\"y\":4}").unwrap()
print(q.x + q.y)
let v: serde_json.Value = serde_json.from_str("[1, 2, 3]").unwrap()
print(v.is_array())
print(std.cmp.max(3, 9), std.cmp.min("b", "a"))
print(std.f64.consts.PI > 3.14)
var a = 1
var b = 2
std.mem.swap(&a, &b)
print(a, b)
