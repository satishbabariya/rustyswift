// Opaque types: `some P` results and parameters, including a generic opaque wrapper.
protocol Formatter {
    func format(_ n: Int) -> String
}

struct Plain: Formatter {
    func format(_ n: Int) -> String { String(n) }
}

struct Padded: Formatter {
    let width: Int
    func format(_ n: Int) -> String {
        var s = String(n)
        while s.count < width {
            s = "0" + s
        }
        return s
    }
}

struct Bracketed<Inner: Formatter>: Formatter {
    let inner: Inner
    func format(_ n: Int) -> String { "[" + inner.format(n) + "]" }
}

func makeFormatter(width: Int) -> some Formatter {
    Bracketed(inner: Padded(width: width))
}

func formatAll(_ xs: [Int], with f: some Formatter) -> String {
    xs.map { f.format($0) }.joined(separator: " ")
}

func twice(_ f: some Formatter) -> some Formatter {
    Bracketed(inner: f)
}

protocol Shape {
    func area() -> Int
    func describe() -> String
}

struct Square: Shape {
    let side: Int
    func area() -> Int { side * side }
    func describe() -> String { "square \(side)" }
}

func biggest(_ a: some Shape, _ b: some Shape) -> String {
    a.area() >= b.area() ? a.describe() : b.describe()
}

func unit() -> some Shape {
    Square(side: 1)
}

print(formatAll([1, 22, 333], with: Plain()))
print(formatAll([1, 22, 333], with: makeFormatter(width: 3)))
print(twice(twice(Plain())).format(5))
print(twice(makeFormatter(width: 2)).format(7))
let u = unit()
print(u.area(), u.describe())
print(biggest(unit(), Square(side: 3)), biggest(Square(side: 2), unit()))
