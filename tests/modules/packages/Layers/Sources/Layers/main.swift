import Geometry
import Model
import Store

let s = Store()
s.add(Item(name: "well", at: Point(x: 1, y: 1)))
s.add(Item(name: "mill", at: Point(x: 9, y: 4)))
print(s.count, s.nearest(to: Point(x: 7, y: 7)) ?? "none")
