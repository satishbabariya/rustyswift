import serde
import Geometry

@derive(Serialize, Deserialize)
struct Row {
    var name: String
    @serde(default: "max")
    var area: Int
}

func row(_ name: String, _ s: Shape) -> Row {
    Row(name: name, area: s.area)
}
