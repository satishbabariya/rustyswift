// Closures as strategies: a pricing engine whose rules are stored closures, taken by name from
// a dictionary, made by factory functions, composed, and applied in order with tracing.
typealias Rule = (Int) -> Int

struct Engine {
    var rules: [(String, Rule)] = []
    mutating func add(_ name: String, _ r: @escaping Rule) {
        rules.append((name, r))
    }
    func apply(_ price: Int) -> Int {
        var p = price
        for (name, r) in copy rules {
            let next = r(p)
            print("  \(name): \(p) -> \(next)")
            p = next
        }
        return p
    }
}

func percentOff(_ pct: Int) -> Rule {
    return { $0 - $0 * pct / 100 }
}

func atLeast(_ minimum: Int) -> Rule {
    return { max($0, minimum) }
}

func compose(_ f: @escaping Rule, _ g: @escaping Rule) -> Rule {
    return { g(f($0)) }
}

let catalog: [String: Rule] = ["half": percentOff(50), "tenth": percentOff(10), "minus5": { $0 - 5 }]
var e = Engine()
e.add("tenth", catalog["tenth"]!)
e.add("minus5", catalog["minus5"]!)
e.add("floor", atLeast(80))
print("total", e.apply(100))
print("total", e.apply(50))
let halfThenMinus = compose(catalog["half"]!, catalog["minus5"]!)
print(halfThenMinus(30), [10, 20, 40].map(halfThenMinus))
