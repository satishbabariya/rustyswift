// A plugin pipeline over `[any Stage]`: existentials with state, a protocol extension used
// through the existential, and an existential stored in a struct.
protocol Stage {
    var label: String { get }
    mutating func process(_ x: Int) -> Int?
}

extension Stage {
    func tag() -> String { "<\(label)>" }
}

struct AddN: Stage {
    let n: Int
    var label: String { "add\(n)" }
    mutating func process(_ x: Int) -> Int? { x + n }
}

struct DropOdd: Stage {
    var dropped = 0
    var label: String { "dropOdd(\(dropped))" }
    mutating func process(_ x: Int) -> Int? {
        if x % 2 != 0 {
            dropped += 1
            return nil
        }
        return x
    }
}

struct RunningMax: Stage {
    var best = Int.min
    var label: String { "max=\(best)" }
    mutating func process(_ x: Int) -> Int? {
        if x > best {
            best = x
        }
        return best
    }
}

struct Pipeline {
    var stages: [any Stage]
    var outputs: [Int] = []

    mutating func feed(_ x: Int) {
        var v = x
        for i in 0..<stages.count {
            guard let next = stages[i].process(v) else { return }
            v = next
        }
        outputs.append(v)
    }

    func labels() -> String {
        stages.map { $0.tag() }.joined()
    }
}

var p = Pipeline(stages: [AddN(n: 1), DropOdd(), RunningMax()])
for x in [3, 4, 9, 2, 7, 11] {
    p.feed(x)
}
print(p.outputs)
print(p.labels())
p.stages.insert(AddN(n: 10), at: 0)
p.stages.removeLast()
p.feed(5)
p.feed(6)
print(p.outputs, p.stages.count)
print(p.labels())
