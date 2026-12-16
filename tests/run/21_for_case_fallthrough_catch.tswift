enum Shape {
    case circle(radius: Double)
    case square(Double)
    case empty
}
enum ParseError: Error {
    case bad(String)
    case empty
}
struct Other: Error {}
func parse(_ s: String) throws -> Int {
    if s.isEmpty { throw ParseError.empty }
    if s == "x" { throw Other() }
    guard let n = Int(s) else { throw ParseError.bad(s) }
    return n
}
let shapes: [Shape] = [.circle(radius: 1.5), .square(2.0), .empty, .circle(radius: 3.0)]
for case .circle(let r) in shapes {
    print("circle", r)
}
let maybe: [Int?] = [1, nil, 3]
for case let .some(x) in borrow maybe {
    print("some", x)
}
for case let x? in maybe where x > 1 {
    print("big", x)
}
for n in [1, 2, 3, 5] {
    switch n {
    case 1:
        print("one")
        fallthrough
    case 2:
        print("one or two")
    case 3:
        print("three")
        fallthrough
    default:
        print("default")
    }
}
for s in ["12", "", "abc", "x"] {
    do {
        let v = try parse(s)
        print("parsed", v)
    } catch let e as ParseError {
        print("parse error", e)
    } catch {
        print("other error")
    }
}
enum Small: Error { case a, b, c }
func pick(_ i: Int) throws(Small) {
    if i == 0 { throw .a }
    if i == 1 { throw .b }
    throw .c
}
for i in 0..<3 {
    do {
        try pick(i)
    } catch .a, .b {
        print("a or b")
    } catch {
        print("c")
    }
}
