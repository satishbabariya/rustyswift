enum Op: String, CaseIterable { case add = "+", sub = "-", mul = "*" }
struct Calc {
    var stack: [Int] = []
    var history: [(Op, Int)] = []
    mutating func eval(_ tokens: String) throws -> Int {
        for t in tokens.split(separator: " ") {
            if let n = Int(t) { stack.append(n); continue }
            guard let op = Op(rawValue: String(t)) else { throw CalcError.badToken(String(t)) }
            guard stack.count >= 2 else { throw CalcError.underflow }
            let b = stack.removeLast(), a = stack.removeLast()
            let r: Int
            switch op { case .add: r = a + b; case .sub: r = a - b; case .mul: r = a * b }
            history.append((op, r)); stack.append(r)
        }
        return stack.last ?? 0
    }
}
enum CalcError: Error, CustomStringConvertible {
    case badToken(String), underflow
    var description: String {
        switch self { case .badToken(let t): return "bad token \(t)"; case .underflow: return "underflow" }
    }
}
var c = Calc()
for e in ["3 4 + 2 *", "1 +", "2 x"] {
    do { print(try c.eval(e)) } catch let e as CalcError { print("error: \(e)") } catch { print(error) }
}
print(c.history.map { "\($0.0.rawValue)=\($0.1)" }, Op.allCases.map(\.rawValue).joined())
let tuples = [(name: "a", score: 3), (name: "b", score: 9), (name: "c", score: 5)]
let best = tuples.max { $0.score < $1.score }!
print(best.name, tuples.sorted { $0.score > $1.score }.map(\.name), tuples.map { $0.score }.reduce(0, +))
let (q, r) = (17 / 5, 17 % 5)
print(q, r, abs(-3), max(2, 9, 4), (1...5).filter { $0.isMultiple(of: 2) })
var s = Set<Character>()
let firstDup = "abcdbe".first { !s.insert($0).inserted }
print(firstDup ?? "-", "xyz".max(by: { $0 < $1 }) ?? "?", "".first ?? "-")
