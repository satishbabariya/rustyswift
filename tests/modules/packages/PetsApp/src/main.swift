import Pets

// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// A library class's protocol conformances and description, inherited by a client subclass;
// casts and a `T: Pet` constraint on it.

class Cat: Pet {
    override func greet() -> String { "meow from \(name)" }
    override var description: String { "Cat(\(name))" }
}

let pets: [Pet] = [Pet(name: "a"), Cat(name: "b")]
print(greetAll([Pet(name: "c"), Cat(name: "d")]))
for p in borrow pets {
    print(p, p.greet())
}
if let c = pets[1] as? Cat { print("cat", c.name) }
print(pets[0] is Cat, pets[1] is Cat)
func show<T: Pet>(_ x: T) -> String { x.greet() }
print(show(Cat(name: "e")))
// a library class's stored property witnessing a `{ get set }` requirement, set on a subclass
func retag<T: Tagged>(_ x: inout T, _ v: Int) { x.tag = v }
var cat = Cat(name: "f")
retag(&cat, 4)
var tagged: any Tagged = Cat(name: "g")
tagged.tag = 9
print(cat.tag, tagged.tag)
