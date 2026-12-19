// error: constructing an object of class type 'Base' with a metatype value must use a 'required' initializer
// Constructing through a metatype needs a `required init`, as in Swift.
class Base {
    class var name: String { "base" }
    init(n: Int) {}
    required init() {}
}
class Sub: Base {
    override class var name: String { "sub" }
}
let t: Base.Type = Sub.self
let a = t.init(n: 1)
let b = t.init()
print(a, b)
