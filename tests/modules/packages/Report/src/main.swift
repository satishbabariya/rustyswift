import serde_json.to_string
import Geometry

let rows = [row("unit", .rectangle(width: 1, height: 1)), row("disc", .circle(radius: 2))]
print(to_string(borrow rows).unwrap())
