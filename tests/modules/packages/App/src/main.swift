import Geometry

let p = Point(x: 3, y: 4)
print(p.distance(to: origin()), p.x, p.text)
print(p == origin(), p.measure())
let shapes: [Shape] = [.circle(radius: 1), .rectangle(width: 2, height: 5)]
print(totalArea(shapes))
do {
    print(try scaled(4))
    print(try scaled(-1))
} catch .negative(let n) {
    print("negative:", n)
}
print(scaleCallCount())
print(Point.made > 0, unitName, gridSize, unitLabel())
unitName = "mm"
Point.made = 100
print(unitLabel(), Point(x: 0, y: 0).x, Point.made)
let tape = Tape(length: 5)
let measures: [any Measurable] = [Ruler(), Point(x: 1, y: 1), copy tape]
let again = copy measures
tape.length = 6
print(again.map { $0.measure() }, measures[0].measure())
// module-qualified names (#265): the library's own name and `Swift`
let q = Geometry.Point(x: 1, y: 2)
let qs: [Geometry.Shape] = [.circle(radius: 2)]
print(Geometry.origin() == Point(x: 0, y: 0), q.x, totalArea(qs), Swift.max(q.x, q.y))
// the library's public overloads by parameter type (#301)
print(describe(Shape.circle(radius: 1)), describe(copy p), describe(q, precise: true), describe(Ruler()))
print(sum(1, 2, 3), sum(Shape.circle(radius: 1), Shape.rectangle(width: 1, height: 2)))
print(Shape.circle(radius: 1).scaled(by: 2).area, Shape.circle(radius: 1).scaled(by: 2.6).area)
// the library's initializers overloaded by parameter type (#326)
print(Shape(3).area, Shape(2.0).area)
// the library's overloads by result type
let un: Int = defaultUnit()
let pn: Double = Point(x: 3, y: 4).norm()
print(un, defaultUnit() as String, Point(x: 3, y: -4).norm() as Int, pn)
