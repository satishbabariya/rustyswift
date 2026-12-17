// Robustness (#346, step 8): misused generic class hierarchies; must end in normal errors.
class A<T> { var v: T; init(v: T) { self.v = v }; func m() -> T { v } }
class B: A<Int> {}
class C: A { }
class D<U>: A<U, U> {}
class E<T>: A<[T?]> { override func m() -> [T?] { [] } }
class F: E<F> {}
class H<T>: T {}
class I: A<Undefined> {}
let x: A = B(v: 1)
let y = B(v: "s")
let z: A<Int> = E<Int>(v: [nil])
print((x as? A<Int>)?.m(), y is C, z as! F)
func f<T: A<Int>>(_ t: T) -> Int { t.m() }
