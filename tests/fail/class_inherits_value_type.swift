// A class inherits from a class and conforms to protocols: a value type in its inheritance
// clause is Swift's error (it used to compile, or to fail in rustc on a generated `__T`).
// error: inheritance from non-protocol, non-class type '[String: Int]'
// error: inheritance from non-protocol, non-class type 'Int'
// error: inheritance from non-protocol, non-class type 'Point'
// not-error: __T
struct Point { var x = 0 }
class Crate: [String: Int] {}
class Counter: Int, Equatable {
    static func == (a: Counter, b: Counter) -> Bool { a === b }
}
class Pin: Point {}
print(Crate(), Counter() == Counter(), Pin())
