// Swift's `override` rules, checked before lowering (class inheritance, step 1).
// error: method does not override any method from its superclass
// error: property does not override any property from its superclass
// error: initializer does not override a designated initializer from its superclass
// error: overriding declaration requires an 'override' keyword
// error: instance method overrides a 'final' instance method
// error: cannot override with a stored property 'name'
// error: property 'size' with type 'String' cannot override a property with type 'Int'
// error: cannot override mutable property with read-only property 'count'
// error: `make()` returns `Animal`
// error: non-@objc instance method 'extra()' is declared in extension of 'Animal' and cannot be overridden
// error: overriding non-@objc declarations from extensions is not supported
// error: 'required' may only be used on 'init' declarations
// error: 'override' can only be specified on class members
// error: 'required' initializer in non-class type 'Point'
// not-error: class inheritance is not supported
class Animal {
    var name = ""
    var size = 0
    var count = 0
    init() {}
    func speak() -> String { "" }
    final func id() -> Int { 0 }
    func make() -> Animal { Animal() }
    func walk() {}
}
extension Animal {
    func extra() {}
}
class Dog: Animal {
    override func fly() {}
    override var wings: Int { 2 }
    override init(x: Int) {}
    func speak() -> String { "woof" }
    override func id() -> Int { 1 }
    override var name = "rex"
    override var size: String { "big" }
    override var count: Int { 3 }
    override func make() -> String { "" }
    override func extra() {}
    required func bad() {}
}
extension Dog {
    override func walk() {}
}
class Solo {
    override func nothing() {}
}
struct Point {
    override func f() {}
    required init() {}
}
