struct Point {
    var x: Int
    func moved(by d: Int) -> Point { Point(x: x + d) }
}
let p = Point(x: 1)
let q = p.moved(by: 2)
let xs = [q.x, p.x]
for v in borrow xs { print(v) }
