// error: reference to generic type 'A' requires arguments in <...>
// error: generic type 'A' specialized with too many type parameters (got 2, but expected 1)
// error: cannot specialize non-generic type 'B'
// error: inheritance from non-protocol, non-class type 'T'
// not-error: E0
// Swift's errors for a superclass named with the wrong number of type arguments, and for a
// generic class inheriting from its own type parameter (#346, step 8).
class A<T> {
    var v: T
    init(v: T) { self.v = v }
}

class B {}

class C: A {}

class D<U>: A<U, U> {}

class E: B<Int> {}

class H<T>: T {}

class Fine: A<Int> {}
