// `@Sendable` closures: a closure that may be sent to another task cannot mutate what it
// captured, and it can only capture Sendable values; a struct or a Sendable class that stores
// one is Sendable. A `@Sendable` closure can be used where a plain closure is expected.
typealias Rule = @Sendable (Int) -> Bool

struct Validator: Sendable {
    let name: String
    let rules: [Rule]
    func check(_ x: Int) -> Bool { rules.allSatisfy { $0(x) } }
}

final class Formatter: Sendable {
    let prefix: String
    let format: @Sendable (Int) -> String
    init(prefix: String, format: @escaping @Sendable (Int) -> String) {
        self.prefix = prefix
        self.format = format
    }
    func render(_ xs: [Int]) -> String {
        xs.map { prefix + format($0) }.joined(separator: ", ")
    }
}

func between(_ lo: Int, _ hi: Int) -> Rule { { $0 >= lo && $0 <= hi } }
func even() -> Rule { { $0 % 2 == 0 } }
func countMatches(_ xs: [Int], _ rule: Rule) -> Int { xs.filter(rule).count }
func keep(_ xs: [Int], where test: (Int) -> Bool) -> [Int] { xs.filter(test) }
func shared<T: Sendable>(_ value: T) -> T { value }

let v = Validator(name: "small even", rules: [between(0, 10), even()])
let xs = [1, 2, 4, 7, 8, 12, 14]
print(v.name, xs.filter { v.check($0) })
print(countMatches(xs, between(5, 13)), countMatches(xs, { $0 > 3 }))

let suffix = "!"
let f = Formatter(prefix: "#", format: { "\($0)" + suffix })
print(shared(f).render([1, 2, 3]))

var handlers: [String: @Sendable (Int) -> Int] = [:]
handlers["double"] = { $0 * 2 }
handlers["square"] = { $0 * $0 }
for key in handlers.keys.sorted() {
    print(key, handlers[key].map { $0(7) } ?? 0)
}

let rule: Rule = even()
let plain: (Int) -> Bool = rule
print(keep(xs, where: rule), keep(xs, where: plain).count)

let task = Task { v.check(6) && f.render([9]) == "#9!" }
print(await task.value)

let s = await withTaskGroup(of: Int.self) { group in
    for x in xs { group.addTask { v.check(x) ? x : 0 } }
    var total = 0
    for await r in group { total += r }
    return total
}
print(s)
