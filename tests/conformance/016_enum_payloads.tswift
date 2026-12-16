// Enums with associated values: matching, binding, where clauses, printing.
enum Shape {
    case circle(radius: Double)
    case rectangle(width: Double, height: Double)
    case triangle(Double, Double, Double)
    case dot
}

func area(_ s: Shape) -> Double {
    switch s {
    case .circle(let r):
        return 3.0 * r * r
    case .rectangle(let w, let h):
        return w * h
    case let .triangle(a, b, c):
        let p = (a + b + c) / 2
        return (p * (p - a) * (p - b) * (p - c)).squareRoot()
    case .dot:
        return 0
    }
}

let shapes: [Shape] = [.circle(radius: 1.5), .rectangle(width: 2, height: 4.5), .triangle(3, 4, 5), .dot]
for s in shapes {
    print(area(s))
}
print(Shape.circle(radius: 2.0))
print(Shape.rectangle(width: 1.0, height: 2.0))
print(Shape.triangle(1.0, 1.0, 1.0))
print(Shape.dot)

enum Token {
    case number(Int)
    case word(String)
    case symbol(Character)
}

let toks: [Token] = [.number(42), .word("hi"), .symbol("+")]
for t in toks {
    switch t {
    case .number(let n) where n > 10:
        print("big number \(n)")
    case .number(let n):
        print("number \(n)")
    case .word(let w):
        print("word \(w) of length \(w.count)")
    case .symbol(let c):
        print("symbol \(c)")
    }
}
print(Token.word("hi"))
print(Token.symbol("+"))
let second = Token.word("yo")
if case .word(let w) = second {
    print("second is \(w)")
}
