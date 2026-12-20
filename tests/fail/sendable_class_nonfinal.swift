// error: non-final class 'Shape' cannot conform to the 'Sendable' protocol
// error: non-final class 'Circle' cannot conform to the 'Sendable' protocol
// error: class 'Leaf' cannot conform to the 'Sendable' protocol
// error: a 'Sendable' class cannot inherit from a non-Sendable class
// not-error: 'Disc'
class Shape: Sendable {
    let sides: Int
    init(sides: Int) { self.sides = sides }
}
class Circle: Shape {}
final class Disc: Circle {}

class Node {}
final class Leaf: Node, Sendable {}
