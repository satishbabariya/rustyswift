// implicit self in extensions of standard types (#43), extension inits keep the memberwise
// initializer (#53), protocol inheritance (#70)
extension String {
    func shout() -> String { uppercased() + "!" }
    var wordCount: Int { split(separator: " ").count }
    func repeated(_ n: Int) -> String {
        var out = ""
        for _ in 0..<n { out += self }
        return out + String(count)
    }
}
extension Array {
    var secondIndex: Int? { count > 1 ? 1 : nil }
}
extension Array where Element: Comparable {
    func isSorted() -> Bool {
        for i in indices.dropFirst() where self[i - 1] > self[i] {
            return false
        }
        return true
    }
}
print("hey".shout(), "a b c".wordCount, "ab".repeated(2))
print([1, 2].secondIndex!, [5].secondIndex == nil)
print([1, 2, 2, 5].isSorted(), [3, 1].isSorted())

struct Temp { var c: Double }
extension Temp {
    init(f: Double) { c = (f - 32.0) * 5.0 / 9.0 }
}
print(Temp(c: 1.5).c, Temp(f: 212.0).c)

protocol Named { var name: String { get } }
protocol Greeter: Named { func greet() -> String }
extension Greeter {
    func greet() -> String { "Hello, \(name)" }
}
struct Dog: Greeter { var name: String }
func both<T: Greeter>(_ g: T) -> String { g.greet() + " / " + g.name }
print(Dog(name: "rex").greet(), both(Dog(name: "fido")))
