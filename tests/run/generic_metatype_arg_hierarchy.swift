// `A.self` of a class with subclasses binds `T` of a generic function, so a member of its
// result is the class's property (a class elsewhere has a stored property of that name)
class A { var name: String { "A" } }
class B: A { override var name: String { "B" } }
class C { let name = "c" }
func gen<T>(_ x: AnyObject, _ t: T.Type) -> T? { x as? T }
let b: AnyObject = B()
print(gen(b, A.self)?.name ?? "nil")
print(gen(C(), A.self)?.name ?? "nil")
print(gen(C(), C.self)?.name ?? "nil")
let a = gen(b, A.self)
print(a?.name ?? "nil")
print(gen(b, B.self)!.name)
