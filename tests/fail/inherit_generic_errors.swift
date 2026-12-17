// The unsupported shape of generic classes in hierarchies (#346), and Swift's errors for a
// generic class named without its arguments.
// error: a `where` clause on a generic class in a hierarchy that constrains more than its type parameters (`T: P`) is not supported in rustyswift yet
// error: generic parameter 'T' could not be inferred in cast to 'Box'
// error: reference to generic type 'Box' requires arguments in <...>
// not-error: __Class
// not-error: E0
class Box<T> {
    var value: T
    init(value: T) { self.value = value }
}

class IntBox: Box<Int> {}

class Has<S: Sequence> where S.Element: Equatable {
    var s: S
    init(_ s: S) { self.s = s }
}

class HasInts: Has<[Int]> {}

let a: AnyObject = IntBox(value: 1)
if let b = a as? Box { print(b.value) }
func f<B: Box>(_ b: B) {}
