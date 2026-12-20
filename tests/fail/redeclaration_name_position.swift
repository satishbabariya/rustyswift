// A method declared twice: "invalid redeclaration" at the second declaration's name, named with
// its argument labels, as Swift reports it.
// error: redeclaration_name_position.swift:8:10
// error: invalid redeclaration of `scaled(by:)`
struct Point {
    var x: Int
    func scaled(by k: Int) -> Point { Point(x: x * k) }
    func scaled(by k: Int) -> Point { Point(x: x + k) }
}
print(Point(x: 1).scaled(by: 2).x)
