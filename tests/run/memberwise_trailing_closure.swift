// A struct's memberwise initializer called with a trailing closure for its last
// (closure-typed) stored property, including a throwing closure and a closure with a default.
enum Failure: Error { case bad(String) }
struct Builtin {
    let name: String
    let arity: Int?
    let run: ([Int]) throws -> Int
}
struct Rule {
    var label = "rule"
    var check: (Int) -> Bool
}
let builtins = [
    Builtin(name: "sum", arity: nil) { $0.reduce(0, +) },
    Builtin(name: "first", arity: 1) { args in
        guard let f = args.first else { throw Failure.bad("empty") }
        return f
    },
]
for b in builtins {
    do {
        print(b.name, b.arity ?? -1, try b.run([4, 5, 6]), try b.run([]))
    } catch {
        print(b.name, "failed:", error)
    }
}
let even = Rule { $0 % 2 == 0 }
let big = Rule(label: "big") { $0 > 100 }
print(even.label, even.check(4), big.label, big.check(7))
