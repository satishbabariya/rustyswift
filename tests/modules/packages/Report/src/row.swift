import serde
import Geometry

@derive(Serialize)
struct Row {
    var name: String
    var area: Int
}

func row(_ name: String, _ s: Shape) -> Row {
    Row(name: name, area: s.area)
}
