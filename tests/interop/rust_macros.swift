// Rust macros from a crate (#427): `#serde_json.json(…)` by path, `#json(…)` after an import.
import serde
import serde_json.json

@derive(Serialize)
struct Point {
    var x: Int
    var y: Int
}

let p = Point(x: 1, y: 2)
let v = #serde_json.json(p)
print(v.to_string())
print(v.is_object(), #json([1, 2, 3]), #json("text"), #json(2.5))
let n = #json(nil as Int?)
print(n.is_null())
