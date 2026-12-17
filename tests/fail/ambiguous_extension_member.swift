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
for (c, n) in zip([Cat(name: "a")], [1]) {
    print(c.intro(), n)
}
// error: ambiguous use of 'intro'
// error: add a type annotation
