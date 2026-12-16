// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).

class Value {
    let text: String
    init(_ x: Int) { text = "int \(x)" }
    init(_ x: String) { text = "string \(x)" }
    convenience init(pair a: Int, _ b: Int) { self.init(a + b) }
}
class Tagged: Value {
    var tag = "t"
}
final class Loud: Value {
    override init(_ x: String) { super.init(x.uppercased()) }
    override init(_ x: Int) { super.init(x * 10) }
}
print(Tagged(1).text, Tagged("a").text, Tagged(pair: 1, 2).text)
print(Loud(2).text, Loud("b").text, Loud(pair: 2, 3).text)
let v: Value = Tagged("z")
print(v.text)
