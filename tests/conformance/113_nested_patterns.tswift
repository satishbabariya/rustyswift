// Pattern matching: nested enum payloads, tuples of enums, optionals inside payloads, `where`
// guards, value-binding in or-patterns, ranges and `~=` in switch, `for case` and `if case`.
enum Token {
    case number(Int)
    case word(String)
    indirect case pair(Token?, Token?)
}

enum Event {
    case key(code: Int, shift: Bool)
    case click(x: Int, y: Int, button: Int)
    case scroll(Int)
}

func describe(_ t: Token) -> String {
    switch t {
    case .number(let n) where n < 0:
        return "negative"
    case .number(0):
        return "zero"
    case .number(1...9):
        return "digit"
    case .number:
        return "big"
    case .word(let w) where w.isEmpty:
        return "empty word"
    case .word(let w):
        return "word(\(w.count))"
    case .pair(nil, nil):
        return "empty pair"
    case .pair(.number(let a)?, .number(let b)?):
        return "numbers \(a + b)"
    case .pair(.word(let w)?, _), .pair(_, .word(let w)?):
        return "has word \(w)"
    case .pair(let a?, nil):
        return "left only " + describe(a)
    case .pair:
        return "other pair"
    }
}

func handle(_ e: Event) -> String {
    switch e {
    case .key(code: 13, _):
        return "enter"
    case .key(let code, shift: true) where (65...90).contains(code):
        return "upper \(Character(Unicode.Scalar(UInt8(code))))"
    case .key(let code, _):
        return "key \(code)"
    case .click(let x, let y, button: 1) where x == y:
        return "diagonal click"
    case .click(0..<100, 0..<100, _):
        return "corner click"
    case let .click(x, y, b):
        return "click \(b) at \(x),\(y)"
    case .scroll(let d) where d > 0, .scroll(let d) where d < -10:
        return "scroll \(d)"
    case .scroll:
        return "small scroll"
    }
}

let tokens: [Token] = [
    .number(-4), .number(0), .number(7), .number(42), .word(""), .word("hey"),
    .pair(nil, nil), .pair(.number(2), .number(3)), .pair(.number(1), .word("x")),
    .pair(.word("y"), nil), .pair(.number(5), nil), .pair(nil, .number(1)),
]
for t in tokens {
    print(describe(t))
}
let events: [Event] = [
    .key(code: 13, shift: true), .key(code: 70, shift: true), .key(code: 70, shift: false),
    .click(x: 5, y: 5, button: 1), .click(x: 5, y: 7, button: 1), .click(x: 500, y: 5, button: 2),
    .scroll(3), .scroll(-20), .scroll(-2),
]
print(events.map(handle).joined(separator: " | "))

let grid: [(Int, Int)] = [(0, 0), (1, 0), (0, 2), (3, 3), (-1, 4)]
for (x, y) in grid {
    switch (x, y) {
    case (0, 0): print("origin")
    case (_, 0): print("on x axis at \(x)")
    case (0, let y): print("on y axis at \(y)")
    case let (a, b) where a == b: print("diagonal \(a)")
    default: print("elsewhere")
    }
}
let maybes: [Int?] = [1, nil, 3, nil, 5]
var total = 0
for case let n? in maybes where n > 1 {
    total += n
}
print(total)
let nested: [Token] = [.pair(.pair(.number(1), nil), nil), .number(3)]
for case .pair(.pair(let inner?, _)?, _) in nested {
    print("deep", describe(inner))
}
