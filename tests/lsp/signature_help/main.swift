struct Point {
    var x: Int
    var y: Int
    func distance(to other: Point, squared: Bool) -> Int { 0 }
}
func add(_ a: Int, to b: Int) -> Int { a + b }
let p = Point(x: 1, y: 2)
let s = add(1, to: p.distance(to: p, 
