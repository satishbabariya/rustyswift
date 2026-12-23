// A conformance that misses requirements, in Swift's words: the type and the protocol, each
// requirement's declaration, and no Rust stub (`todo!()`) or trait wording.
// error: type 'Square' does not conform to protocol 'Shape'
// error: type 'Tag' does not conform to protocol 'Shape'
// error: protocol requires `area`
// error: do you want to add protocol stubs?
// not-error: trait
// not-error: todo!
// not-error: E0046
protocol Shape {
    func area() -> Double
    var name: String { get }
}
struct Square: Shape {
    var side: Double
}
enum Tag: Shape {
    case a
    var name: String { "tag" }
}
print(Square(side: 2).side, Tag.a.name)
