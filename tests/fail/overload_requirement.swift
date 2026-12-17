// Overloads by type of a protocol requirement's name are not supported: a witness is found by
// its name (#301).
protocol Drawable { func draw(_ x: Int) -> String }
struct Pen: Drawable {
    func draw(_ x: Int) -> String { "int" }
    func draw(_ x: String) -> String { "string" }
}
print(Pen().draw(1))
// error: overloads of `draw(_:)` differ only in parameter types
