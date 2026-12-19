// A struct, an array or a dictionary passed to `serde_json.to_string` (which takes `&T`) is lent
// when rustc wants a borrow, by name or by path; `from_str` gets a `String` as `&str` (#427)
import serde
import serde_json.to_string

@derive(Serialize, Deserialize)
struct Point {
    var x: Int
    var y: Int
}

let p = Point(x: 1, y: 2)
let json = to_string(p).unwrap()
print(json)
let back: Point = serde_json.from_str(json).unwrap()
print(back.x, back.y)
print(serde_json.to_string(back).unwrap())
let ps = [Point(x: 3, y: 4), p]
print(serde_json.to_string(ps).unwrap())
print(serde_json.to_string_pretty(Point(x: 5, y: 6)).unwrap())
// still usable afterwards
print(p.x, ps.count)
