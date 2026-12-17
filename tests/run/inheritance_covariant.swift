// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// Covariant overrides (#350): an override returning a subclass, or a value for an optional.
class Animal {
    let name: String
    init(name: String) { self.name = name }
    func copy() -> Animal { Animal(name: name) }
    func mate() -> Animal? { nil }
    func kind() -> String { "animal" }
}

class Dog: Animal {
    override func copy() -> Dog { Dog(name: name + "'") }
    override func mate() -> Dog { Dog(name: "mate of " + name) }
    override func kind() -> String { "dog" }
    func bark() -> String { name + " barks" }
}

final class Puppy: Dog {
    override func copy() -> Puppy { Puppy(name: name + "*") }
    override func kind() -> String { "puppy" }
}

let d: Dog = Dog(name: "rex").copy()
print(d.name, d.bark())
let p: Puppy = Puppy(name: "bit").copy()
print(p.name, p.kind())
let a: Animal = Puppy(name: "zed")
print(a.copy().name, a.copy().kind(), a.mate()?.name ?? "none")
let asDog: Dog = Puppy(name: "q")
print(asDog.copy().bark(), asDog.mate().bark())
let animals: [Animal] = [Animal(name: "x"), Dog(name: "y"), Puppy(name: "z")]
for x in borrow animals {
    print(x.copy().name, x.copy().kind(), x.mate()?.name ?? "none")
}

protocol Copier { func duplicate() -> Shape }

class Shape: Copier, CustomStringConvertible {
    func duplicate() -> Shape { Shape() }
    func parent() -> Shape? { nil }
    func sized(_ k: Int) -> Shape { self }
    var description: String { "shape" }
    func twice() -> Shape { duplicate().duplicate() }
}

final class Circle: Shape {
    var r = 1
    override func duplicate() -> Circle {
        let cc = Circle()
        cc.r = r + 1
        return cc
    }
    override func parent() -> Circle? { r > 1 ? Circle() : nil }
    override func sized(_ k: Int) -> Circle {
        let sh = super.sized(k)
        print("super gave", sh)
        let cc = duplicate()
        cc.r = k
        return cc
    }
    override var description: String { "circle \(r)" }
    func area() -> Int { r * r * 3 }
}

class Box<T> {
    func make() -> Box<T> { Box<T>() }
    func tag() -> String { "box" }
}

class IntBox: Box<Int> {
    override func make() -> IntBox { IntBox() }
    override func tag() -> String { "intbox" }
}

let cc = Circle()
print(cc.duplicate().area(), cc.duplicate().duplicate().r)
print(cc.parent() == nil, cc.duplicate().parent()?.r ?? 0)
print(cc.sized(4).area())
let sh: Shape = copy cc
print(sh.duplicate(), sh.twice())
let cp: any Copier = cc
print(cp.duplicate())
print(IntBox().make().tag())
let bx: Box<Int> = IntBox()
print(bx.make().tag())
