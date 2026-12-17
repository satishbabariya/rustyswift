// Overloads by parameter type that are generic, have default or variadic parameters, or are
// `public` (#301). Swift prefers a concrete parameter type to a generic one, and an overload
// that leaves fewer defaults out.
func show<T>(_ x: T) -> String { "value" }
func show(_ x: String) -> String { "string \(x)" }
print(show("a"))
print(show(42))
print(show([1, 2]))

// a generic constraint takes part in the choice
protocol Shape { func area() -> Double }
struct Square: Shape { var side: Double; func area() -> Double { side * side } }
func measure<T: Shape>(_ x: T) -> String { "shape \(x.area())" }
func measure<T: Comparable>(_ x: T) -> String { "comparable \(x)" }
func measure(_ x: String) -> String { "text \(x.count)" }
print(measure(Square(side: 3)))
print(measure(7))
print(measure("four"))

// generic element types
func first<T>(_ xs: [T]) -> String { "array of \(xs.count)" }
func first(_ x: Int) -> String { "int \(x)" }
print(first([1, 2, 3]))
print(first(5))

// default arguments
func pad(_ x: Int, width: Int = 4) -> String {
    var s = String(x)
    while s.count < width { s = "0" + s }
    return s
}
func pad(_ x: String, width: Int = 4) -> String {
    var s = x
    while s.count < width { s = "." + s }
    return s
}
print(pad(7))
print(pad("ab"))
print(pad(7, width: 2))
print(pad("ab", width: 6))

// variadic parameters
func total(_ xs: Int...) -> Int { xs.reduce(0, +) }
func total(_ xs: Double...) -> Double { xs.reduce(0, +) }
print(total(1, 2, 3))
print(total(1.5, 2.5))

// methods, and public functions
public struct Log {
    public var lines: [String] = []
    public mutating func add(_ x: Int, tag: String = "n") { lines.append("\(tag)=\(x)") }
    public mutating func add(_ x: String, tag: String = "s") { lines.append("\(tag)=\(x)") }
    public mutating func add<T>(_ xs: [T]) { lines.append("list of \(xs.count)") }
}
var log = Log()
log.add(1)
log.add("x", tag: "t")
log.add([true, false])
print(log.lines)
