// `as? any P`, `is P`, `as! any A & B` from existentials, generic values and `Any`: the
// conformance tables the compiler emits per protocol cast to
protocol Named { var name: String { get } }
protocol Aged { var age: Int { get } }
protocol Drawable { func draw() -> String }
typealias Person = Named & Aged
protocol Container { associatedtype Item; var items: [Item] { get } }
protocol Base { func id() -> Int }
protocol Derived: Base { func extra() -> String }

struct Kid: Named, Aged { var name: String; var age: Int }
struct Robot: Named { var name: String }
struct Label: Named, Drawable { var text: String; var name: String { "label \(text)" }; func draw() -> String { "[\(text)]" } }
struct Bag: Container { var items: [Int] }
extension Int: Named { var name: String { "int \(self)" } }
class Animal: Named { var name: String { "animal" } }
class Dog: Animal { override var name: String { "dog" } }
struct S: Derived { func id() -> Int { 1 }; func extra() -> String { "s" } }
struct T2: Base { func id() -> Int { 2 } }
enum E: Base { case a; func id() -> Int { 3 } }

// from an existential
let named: [any Named] = [Kid(name: "Ann", age: 7), Robot(name: "R2"), Label(text: "hi"), 7]
for n in named {
    if let d = n as? Drawable { print("draws", d.draw()) }
    if let p = n as? any Named & Aged { print(p.name, p.age) }
    if let p = n as? any Person { print("person", p.age) }
    print(n.name, n is Person, n is any Aged & Named)
}
let d = named[2] as! any Drawable
print(d.draw())
// from a composition
let people: [any Named & Aged] = [Kid(name: "Bo", age: 3)]
for p in people {
    if let k = p as? Kid { print("kid", k.name) }
    print(p is Kid, p is Drawable)
}
// `is` with a protocol with associated types; subclasses conform through their superclass
let stuff: [Any] = [Bag(items: [1]), Kid(name: "Cy", age: 1), 5, Dog()]
for s in stuff { print(s is any Container, s is Named) }
if let n = stuff[3] as? any Named { print(n.name) }
// refined protocols, enums, generic values, optionals
func probe<V>(_ v: V) -> String {
    if let d = v as? any Derived { return "derived \(d.extra())" }
    if let b = v as? any Base { return "base \(b.id())" }
    return "none"
}
print(probe(S()), probe(T2()), probe(E.a), probe(1))
let bs: [any Base] = [S(), T2(), E.a]
print(bs.map { ($0 as? any Derived)?.extra() ?? "-" })
print(bs.filter { $0 is E }.count)
let anyD = bs[0] as! any Derived
print(anyD.extra(), anyD.id())
let opt: (any Base)? = S()
if let d = opt as? any Derived { print("opt derived", d.extra()) }
print(opt is S, (nil as (any Base)?) is S)
