import Geometry
import Model
import Store

let s = Store()
print(s.nearest(to: Point(x: 0, y: 0)) ?? "empty")
s.add(Item(name: "a", at: Point(x: 3, y: 0)))
print(s.nearest(to: Point(x: 0, y: 0)) ?? "empty")
