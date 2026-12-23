let track = Track(
    title: "Morning \"loop\"",
    points: [Point(x: 0, y: 0), Point(x: 3, y: 4)],
    rating: 4.5,
    tags: ["hills": 2, "coast": 1]
)
let encoders: [any Encoder] = [JSONEncoder(), OutlineEncoder(indent: 1), StatsEncoder()]
for e in encoders {
    print("== \(e.name)")
    print(e.encode(value: track))
}

let json = JSONEncoder()
print(json.encodeAll([1, 2, 3]), json.encodeAll(["a\nb"]), json.encode(value: [true, false]))
let maybe: Int? = nil
print(json.encode(value: maybe), json.encode(value: Optional(7)), json.encode(value: [[1], [2, 3]]))
print(json.encode(value: ["b": 2.5, "a": 1.0]))

// Decoding back
let node = track.serialized()
if let back = Track(from: node) {
    print("title:", back.title, "points:", back.points.map { "(\($0.x),\($0.y))" }.joined(), "rating:", back.rating ?? -1)
    print("same points:", back.points == track.points)
}
print(Point(from: Point(x: 9, y: 8).serialized()) ?? Point(x: -1, y: -1))
print(Point(from: .object([("kind", .string("track"))])) == nil, Int(from: .string("x")) == nil, Double(from: .int(3))!)
print(node["points"]!, node["missing"] == nil)
