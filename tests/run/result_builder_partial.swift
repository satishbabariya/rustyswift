// `buildPartialBlock` (SE-0348): a block combined pairwise, here into a value whose type grows
// with each component (like a regex builder's captures), and a builder with no `buildBlock`.

struct Capture<Output> {
    var describe: String
    var output: Output
}

@resultBuilder
enum PairBuilder {
    static func buildPartialBlock<A>(first: Capture<A>) -> Capture<A> { first }
    static func buildPartialBlock<A, B>(accumulated: Capture<A>, next: Capture<B>) -> Capture<(A, B)> {
        Capture(describe: accumulated.describe + " " + next.describe, output: (accumulated.output, next.output))
    }
}

func capture(@PairBuilder _ body: () -> Capture<(Int, String)>) -> Capture<(Int, String)> { body() }
func capture3(@PairBuilder _ body: () -> Capture<((Int, String), Bool)>) -> Capture<((Int, String), Bool)> { body() }

let two = capture {
    Capture(describe: "number", output: 7)
    Capture(describe: "word", output: "seven")
}
print(two.describe, two.output.0, two.output.1)

let three = capture3 {
    Capture(describe: "n", output: 1)
    Capture(describe: "s", output: "one")
    Capture(describe: "b", output: true)
}
print(three.describe, three.output.0.0, three.output.0.1, three.output.1)

// a sum builder: `buildPartialBlock` with `buildExpression`, `buildOptional` and `buildArray`;
// `buildBlock()` for an empty body only
@resultBuilder
struct Sum {
    static func buildExpression(_ n: Int) -> Int { n }
    static func buildExpression(_ s: String) -> Int { s.count }
    static func buildPartialBlock(first: Int) -> Int { first }
    static func buildPartialBlock(accumulated: Int, next: Int) -> Int { accumulated + next }
    static func buildBlock() -> Int { 0 }
    static func buildOptional(_ n: Int?) -> Int { n ?? 0 }
    static func buildArray(_ ns: [Int]) -> Int { ns.reduce(0, +) }
    static func buildEither(first n: Int) -> Int { n }
    static func buildEither(second n: Int) -> Int { -n }
}

@Sum func total(_ xs: [Int], bonus: Bool) -> Int {
    1
    "four"
    for x in xs {
        x
        x
    }
    if bonus {
        100
    }
    if xs.count > 2 {
        1000
    } else {
        1000
    }
}
print(total([1, 2], bonus: true))
print(total([1, 2, 3], bonus: false))

enum Totals {
    @Sum static var nothing: Int {
    }
}
print(Totals.nothing)
