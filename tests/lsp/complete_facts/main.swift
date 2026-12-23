struct Point {
    var x: Int
    func moved(by d: Int) -> Point { Point(x: x + d) }
}

let v = [1, 2].reduce(Point(x: 0)) { p, n in p.moved(by: n) }
print(v.x)
