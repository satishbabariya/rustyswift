protocol Shape {
    var name: String { get }
    var area: Double { get }
    func scaled(by k: Double) -> Self
}

extension Shape {
    /// A default every shape gets; `Square` overrides it.
    func summary() -> String { "\(name) of area \(rounded(area))" }
}

func rounded(_ x: Double) -> String {
    let r = (x * 100).rounded() / 100
    return "\(r)"
}

struct Circle: Shape {
    var radius: Double
    var name: String { "circle" }
    var area: Double { 3.14159 * radius * radius }
    func scaled(by k: Double) -> Circle { Circle(radius: radius * k) }
}

struct Square: Shape {
    var side: Double
    var name: String { "square" }
    var area: Double { side * side }
    func scaled(by k: Double) -> Square { Square(side: side * k) }
    func summary() -> String { "a \(side)x\(side) square" }
}

extension Collection where Element: Shape {
    var totalArea: Double { reduce(0) { $0 + $1.area } }
    func largest() -> Element? { self.max { $0.area < $1.area } }
}

extension Sequence where Element == Int {
    func sumOfSquares() -> Int { reduce(0) { $0 + $1 * $1 } }
}

extension Array where Element: Comparable {
    func isSorted() -> Bool { zip(self, dropFirst()).allSatisfy { $0 <= $1 } }
}

/// Opaque results: callers see only `some Sequence<Int>` / `some Collection<String>`.
func evens(upTo n: Int) -> some Sequence<Int> {
    stride(from: 0, through: n, by: 2)
}

func words(in text: String) -> some Collection<String> {
    text.split(separator: " ").map(String.init)
}

func biggest(_ shapes: [any Shape]) -> any Shape {
    shapes.max { $0.area < $1.area }!
}

func doubled<S: Shape>(_ s: S) -> some Shape { s.scaled(by: 2) }

func sum(_ xs: any Collection<Int>) -> Int { xs.reduce(0, +) }

func shout(_ xs: some Sequence<String>) -> String {
    xs.map { $0.uppercased() }.joined(separator: " ")
}

func countAll(_ groups: [any Collection<Int>]) -> Int {
    groups.reduce(0) { $0 + $1.count }
}
