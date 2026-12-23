// A string-array builder (result builders, SE-0289): fixed-arity `buildBlock` overloads, a
// `static` function and an extension's method marked with it, `$0` in a builder closure,
// throwing closures, and `let`/`var` declarations that are not part of the result.

@resultBuilder
struct LinesBuilder {
    static func buildBlock() -> [String] { [] }
    static func buildBlock(_ a: [String]) -> [String] { a }
    static func buildBlock(_ a: [String], _ b: [String]) -> [String] { a + b }
    static func buildBlock(_ parts: [String]...) -> [String] { parts.flatMap { $0 } }
    static func buildExpression(_ s: String) -> [String] { [s] }
    static func buildExpression(_ ss: [String]) -> [String] { ss }
    static func buildExpression(_ n: Int) -> [String] { [String(n)] }
    static func buildOptional(_ c: [String]?) -> [String] { c ?? [] }
    static func buildEither(first c: [String]) -> [String] { c }
    static func buildEither(second c: [String]) -> [String] { c }
    static func buildArray(_ c: [[String]]) -> [String] { c.flatMap { $0 } }
}

func lines(@LinesBuilder _ make: () -> [String]) -> [String] { make() }

print(lines { })
print(lines { "one" })
print(lines {
    "one"
    "two"
})
print(lines {
    "a"
    "b"
    "c"
    ["d", "e"]
    42
})

struct Report {
    var title: String
    var entries: [(String, Int)]

    @LinesBuilder
    static func header(_ t: String) -> [String] {
        "== " + t + " =="
    }

    @LinesBuilder
    var text: [String] {
        Report.header(title)
        for (name, n) in entries {
            let padded = name + ":"
            "\(padded) \(n)"
        }
        for (_, n) in entries {
            n
        }
        if entries.isEmpty {
            "(empty)"
        }
    }
}

print(Report(title: "fruit", entries: [("apples", 3), ("pears", 5)]).text)
print(Report(title: "none", entries: []).text)

extension Array where Element == String {
    func appending(@LinesBuilder _ more: () -> [String]) -> [String] {
        self + more()
    }
}
print(["x"].appending {
    "y"
    "z"
})

// a closure parameter used as `$0`
func numbered(_ count: Int, @LinesBuilder line: (Int) -> [String]) -> [String] {
    var out: [String] = []
    for i in 1...count {
        out += line(i)
    }
    return out
}
print(numbered(3) {
    "line \($0)"
    if $0 == 3 {
        "last"
    }
})

// a throwing builder closure
enum Bad: Error {
    case negative(Int)
}
func checked(_ n: Int) throws -> String {
    if n < 0 {
        throw Bad.negative(n)
    }
    return "ok \(n)"
}
func tryLines(@LinesBuilder _ make: () throws -> [String]) rethrows -> [String] { try make() }

do {
    print(try tryLines {
        try checked(1)
        try checked(2)
    })
    print(try tryLines {
        try checked(3)
        try checked(-4)
    })
} catch Bad.negative(let n) {
    print("negative:", n)
}
