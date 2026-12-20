// Unapplied methods of `self` passed as functions: `xs.map(encode)`, `xs.forEach(self.visit)`
protocol Coder { func code(_ n: Int) -> String }
extension Coder {
    func code<T: CustomStringConvertible>(value: T) -> String { code(value.description.count) }
}

struct Brackets: Coder {
    func code(_ n: Int) -> String { "<\(n)>" }
    func all(_ xs: [Int]) -> String { xs.map(code).joined(separator: ",") }
}

struct Scale {
    let k: Int
    func scaled(_ x: Int) -> String { "\(x * k)" }
    func all(_ xs: [Int]) -> String { xs.map(scaled).joined(separator: ",") }
    func viaSelf(_ xs: [Int]) -> String { xs.map(self.scaled).joined(separator: "-") }
    func twice(_ f: (Int) -> String) -> String { f(1) + f(2) }
    func both() -> String { twice(scaled) }
    func add(_ a: Int, _ b: Int) -> Int { a + b }
    func sums(_ xs: [(Int, Int)]) -> [Int] { xs.map(add) }
}

final class Tally {
    var total = 0
    private func visit(_ x: Int) { total += x }
    func run(_ xs: [Int]) -> Int {
        xs.forEach(visit)
        xs.forEach(self.visit)
        return total
    }
}

print(Brackets().all([1, 2]), Brackets().code(value: "abc"))
print(Scale(k: 2).all([1, 2, 3]), Scale(k: 3).viaSelf([1, 2]), Scale(k: 3).both(), Scale(k: 1).sums([(1, 2), (3, 4)]))
print(Tally().run([4, 5]))
