import serde_json.to_string
import serde_json.from_str
import Geometry

let rows = [row("unit", .rectangle(width: 1, height: 1)), row("disc", .circle(radius: 2))]
print(to_string(borrow rows).unwrap())
let parsed: Row = from_str("{\"name\":\"big\"}").unwrap()
print(parsed.name, parsed.area)
