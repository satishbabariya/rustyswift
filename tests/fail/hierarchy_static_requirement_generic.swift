// error: 'Box' conforms to 'Kind': a static requirement ('kind') met by a generic class in a hierarchy is not supported in rustyswift yet
// not-error: 'Crate' conforms
protocol Kind { static var kind: String { get } }
class Box<T>: Kind {
    class var kind: String { "box" }
}
class Crate<T>: Box<T> {}
print(Box<Int>.kind, Crate<Int>.kind)
