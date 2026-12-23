// trap: Could not cast value to 'any Drawable'
protocol Named { var name: String { get } }
protocol Drawable { func draw() -> String }
struct Robot: Named { var name: String }
let n: any Named = Robot(name: "R2")
print(n.name)
let d = n as! any Drawable
print(d.draw())
