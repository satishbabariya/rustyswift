// A protocol-extension member shadowed by a refining protocol's extension is chosen by the
// receiver's static type; when rustyswift cannot tell that type, it asks for an annotation.
protocol Animal {
    var name: String { get }
}
extension Animal {
    func intro() -> String { "animal \(name)" }
}
protocol Pet: Animal {}
extension Pet {
    func intro() -> String { "pet \(name)" }
}
struct Cat: Pet { let name: String }
// (a generic function value's result type is not tracked)
func same<T>(_ x: T) -> T { x }
let c = Optional(Cat(name: "a")).map(same)!
print(c.intro())
// error: ambiguous use of 'intro'
// error: add a type annotation
