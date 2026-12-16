struct Pipeline {
    var steps: [(Int) -> Int] = []
    mutating func add(_ f: @escaping (Int) -> Int) { steps.append(f) }
    mutating func add(_ k: Int) { steps.append { $0 + k } }
    func run(_ x: Int) -> Int { steps.reduce(x) { acc, f in f(acc) } }
}
var p = Pipeline()
p.add(3)
p.add { $0 * 2 }
print(p.run(1))
