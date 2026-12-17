// serde (built by tests/interop/deps) with serde_json round-tripping: structs, enums with
// payloads, optionals, arrays, a generic struct, and a decoding error.
import serde
import serde_json.to_string
import serde_json.to_string_pretty
import serde_json.from_str

@derive(Serialize, Deserialize, PartialEq)
struct Point {
    var x: Int
    var y: Int
}

@derive(Serialize, Deserialize)
enum Shape {
    case circle(center: Point, radius: Double)
    case polygon([Point])
    case empty
}

@derive(Serialize, Deserialize)
struct Drawing {
    var title: String
    var tags: [String]
    var author: String?
    var shapes: [Shape]
}

@derive(Serialize)
struct Pair<T> {
    var first: T
    var second: T
}

let p = Point(x: 1, y: 2)
let json = to_string(borrow p).unwrap()
print(json)
let back: Point = from_str(borrow json).unwrap()
print(back.x, back.y, back == p)

let d = Drawing(title: "demo", tags: ["a", "b"], author: nil,
                shapes: [.circle(center: copy p, radius: 1.5), .polygon([p, Point(x: 3, y: 4)]), .empty])
let text = to_string(borrow d).unwrap()
print(text)
let d2: Drawing = from_str(borrow text).unwrap()
print(d2.title, d2.tags.count, d2.shapes.count)
print(to_string_pretty(borrow Pair(first: 1, second: 2)).unwrap())

let incomplete = "{\"x\": 1}"
let bad: Result<Point, serde_json.Error> = from_str(borrow incomplete)
switch bad {
case .success(let q): print("parsed", q.x)
case .failure(let e): print("error:", e)
}
