// stored tuples holding closures through a type alias (#207)
typealias Rule = (Int) -> Int
struct Pipeline {
    var rules: [(String, Rule)] = []
    var fallback: (String, Rule)? = nil
    func run(_ x: Int) -> Int {
        rules.reduce(x) { acc, r in r.1(acc) }
    }
}
var p = Pipeline()
p.rules.append(("double", { $0 * 2 }))
p.rules.append(("inc", { $0 + 1 }))
print(p.rules.count, p.rules.map { $0.0 }, p.run(5))
print(p.fallback == nil)
let rs: [(name: String, apply: Rule)] = [(name: "sq", apply: { $0 * $0 })]
for r in rs { print(r.name, r.apply(7)) }
let t: (String, Rule) = ("neg", { -$0 })
print(t.0, t.1(3))

// a protocol refining Error makes its conformers errors (#227)
protocol AppError: Error {
    var code: Int { get }
}
protocol HTTPError: AppError {}
struct NotFound: HTTPError {
    var code: Int { 404 }
}
enum Bad: AppError {
    case worse
    var code: Int { 500 }
}
func load(_ n: Int) throws -> Int {
    if n == 0 { throw NotFound() }
    if n == 1 { throw Bad.worse }
    return n
}
for n in 0...2 {
    do {
        print(try load(n))
    } catch let e as NotFound {
        print("not found", e.code)
    } catch {
        print("other", error)
    }
}
