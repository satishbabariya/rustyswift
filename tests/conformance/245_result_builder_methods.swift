// Result builders: which of the builder's methods Swift's transform calls, and in what order.
// `buildEither` forms a left-biased balanced tree over the branches of an `if` chain or a
// `switch`; a chain without `else` is wrapped in `buildOptional`; `buildPartialBlock` (SE-0348)
// combines a block when the builder has it; `buildFinalResult` wraps the outermost result.

@resultBuilder
enum Trace {
    static func buildBlock(_ parts: String...) -> String { "B(" + parts.joined(separator: ",") + ")" }
    static func buildExpression(_ s: String) -> String { "E(" + s + ")" }
    static func buildExpression(_ n: Int) -> String { "N(\(n))" }
    static func buildOptional(_ c: String?) -> String { "O(" + (c ?? "nil") + ")" }
    static func buildEither(first c: String) -> String { "F(" + c + ")" }
    static func buildEither(second c: String) -> String { "S(" + c + ")" }
    static func buildArray(_ c: [String]) -> String { "A[" + c.joined(separator: ",") + "]" }
    static func buildLimitedAvailability(_ c: String) -> String { "L(" + c + ")" }
    static func buildFinalResult(_ c: String) -> String { "R(" + c + ")" }
}

func trace(@Trace _ body: () -> String) -> String { body() }

for n in 0..<6 {
    print(trace {
        switch n {
        case 0: "a"
        case 1: "b"
        case 2: "c"
        case 3: "d"
        case 4: "e"
        default: "f"
        }
    })
}

for n in 0..<4 {
    print(trace {
        if n == 0 {
            "a"
        } else if n == 1 {
            "b"
        } else if n == 2 {
            "c"
        }
    })
}

for n in 0..<3 {
    print(trace {
        if n == 0 { 0 } else if n == 1 { 1 } else { 2 }
    })
}

let maybe: Int? = 7
print(trace {
    if let m = maybe {
        m
        "after"
    }
    if case .some(let v) = maybe, v > 10 {
        v
    }
    for i in 1...3 where i != 2 {
        i
    }
    do {
        "in do"
    }
    "end"
})
print(trace {})

// buildPartialBlock: preferred over buildBlock for a block that is not empty
@resultBuilder
enum Joined {
    static func buildExpression(_ s: String) -> String {
        print("  expression \(s)")
        return s
    }
    static func buildPartialBlock(first: String) -> String {
        print("  first \(first)")
        return first
    }
    static func buildPartialBlock(accumulated: String, next: String) -> String {
        print("  accumulated \(accumulated) next \(next)")
        return accumulated + "+" + next
    }
    static func buildBlock() -> String {
        print("  empty block")
        return "()"
    }
    static func buildOptional(_ s: String?) -> String { s ?? "-" }
}

func join(@Joined _ body: () -> String) -> String { body() }
print(join {
    "a"
    "b"
    if true {
        "c"
        "d"
    }
    if false {
        "x"
    }
    "e"
})
print(join {})

// a generic builder, applied with its argument or with the callee's generic parameter
@resultBuilder
struct ArrayBuilder<Element> {
    static func buildExpression(_ e: Element) -> [Element] { [e] }
    static func buildBlock(_ parts: [Element]...) -> [Element] { parts.flatMap { $0 } }
    static func buildOptional(_ c: [Element]?) -> [Element] { c ?? [] }
    static func buildEither(first c: [Element]) -> [Element] { c }
    static func buildEither(second c: [Element]) -> [Element] { c }
    static func buildArray(_ c: [[Element]]) -> [Element] { c.flatMap { $0 } }
}

func ints(@ArrayBuilder<Int> _ f: () -> [Int]) -> [Int] { f() }
func array<T>(@ArrayBuilder<T> _ f: () -> [T]) -> [T] { f() }

print(ints {
    1
    2
    for i in 3...5 {
        i * 10
    }
})
let flag = ints({ 0 }).isEmpty
let words: [String] = array {
    "a"
    if flag {
        "b"
    } else {
        "c"
    }
}
print(words)
print(array {
    1.5
    2.5
})
