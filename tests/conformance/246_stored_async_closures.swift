// Async closures stored in variables, properties and arrays, and returned from functions.
func fetchScore(_ name: String) async -> Int {
    await Task.yield()
    return name.count * 10
}

enum ValidationError: Error {
    case tooLow(Int)
}

typealias Validator = (Int) async throws -> Int

func minimum(_ floor: Int) -> Validator {
    return { score in
        if score < floor { throw ValidationError.tooLow(score) }
        return score
    }
}

struct Rule {
    let label: String
    let check: Validator
}

final class Scoreboard {
    var lookup: (String) async -> Int
    var rules: [Rule] = []

    init(lookup: @escaping (String) async -> Int) {
        self.lookup = lookup
    }

    func addRule(_ label: String, _ check: @escaping Validator) {
        rules.append(Rule(label: label, check: check))
    }

    func evaluate(_ name: String) async -> [String] {
        let score = await lookup(name)
        var lines: [String] = []
        for rule in rules {
            do {
                let s = try await rule.check(score)
                lines.append("\(name) \(rule.label): ok \(s)")
            } catch {
                lines.append("\(name) \(rule.label): \(error)")
            }
        }
        return lines
    }
}

func makeTally() -> (Int) async -> Int {
    var total = 0
    return { x in
        total += x
        return total
    }
}

let board = Scoreboard(lookup: { await fetchScore($0) })
board.addRule("min 30", minimum(30))
board.addRule("even", { s in
    if s % 20 != 0 { throw ValidationError.tooLow(s) }
    return s / 2
})
for line in await board.evaluate("ada") {
    print(line)
}
board.lookup = { name in name == "bob" ? 100 : 0 }
for line in await board.evaluate("bob") {
    print(line)
}

let tally = makeTally()
var last = 0
for x in [3, 4, 5] {
    last = await tally(x)
}
print("tally", last)

let doubled = { (x: Int) async -> Int in
    await Task.yield()
    return x * 2
}
let steps: [(Int) async -> Int] = [doubled, { $0 + 1 }, doubled]
var value = 5
for step in steps {
    value = await step(value)
}
print("value", value)
