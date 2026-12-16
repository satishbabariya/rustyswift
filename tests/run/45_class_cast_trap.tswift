// trap: Could not cast value to 'main.Circle'
// `as!` to the wrong class traps.

protocol Shape: AnyObject {
    func area() -> Double
}

final class Circle: Shape {
    init() {}
    func area() -> Double { 3.0 }
}

final class Square: Shape {
    init() {}
    func area() -> Double { 4.0 }
}

let shapes: [any Shape] = [Square(), Circle()]
let c = shapes[1] as! Circle
print(c.area())
let d = shapes[0] as! Circle
print(d.area())
