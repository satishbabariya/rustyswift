// `private` (SE-0169): a private member is visible in its type's declaration, in the
// extensions of the type in the same file, and in the types nested in them; `private(set)`
// keeps the getter internal (the setter's restriction is not checked).
struct Counter {
    private var count = 0
    private(set) var total = 0
    private struct Step { var by: Int }
    private static func make() -> Counter { Counter() }
    private init(start: Int) { count = start }
    init() {}
    mutating func bump() { count += 1; total += 1 }
    static func starting(at n: Int) -> Counter { Counter(start: n) }
    // a nested type sees the enclosing type's private members
    struct View {
        func show(_ c: Counter) -> Int { c.count + Counter.make().count }
    }
}

// an extension in the same file sees them too, and the declaration sees the extension's
extension Counter {
    private var doubled: Int { count * 2 }
    func current() -> Int { count }
    mutating func step() { let s = Step(by: 2); count += s.by; total += s.by }
}
extension Counter {
    func report() -> String { "count \(count), doubled \(doubled), total \(total)" }
}

struct Box<T> {
    private var items: [T] = []
    mutating func add(_ x: T) { items.append(x) }
    private subscript(i: Int) -> T { items[i] }
    func first() -> T? { items.isEmpty ? nil : self[0] }
}
extension Box {
    var size: Int { items.count }
}

// a protocol extension's private member, used in the same extension
protocol Named { var name: String { get } }
extension Named {
    private func shout() -> String { name.uppercased() }
    func greet() -> String { "hi " + shout() }
}
struct Person: Named { var name = "ada" }

enum Mode {
    case a, b
    private var code: Int { self == .a ? 1 : 2 }
    private static let prefix = "m"
    var label: String { Mode.prefix + "\(code)" }
}

class Account {
    private var balance = 0
    private func log(_ s: String) { print("log:", s) }
    func deposit(_ x: Int) { balance += x; log("deposit \(x)") }
    var shown: Int { balance }
    // a closure in a method sees them as the method does
    func apply(_ xs: [Int]) { xs.forEach { self.balance += $0 } }
}
final class Savings: Account {
    func addInterest() { deposit(shown / 10) }
}

// a private name of the file's own and a member of the same name are different things
private func count() -> Int { 42 }

var c = Counter()
c.bump()
c.step()
print(c.current(), c.total, Counter.View().show(c))
print(c.report())
print(Counter.starting(at: 5).current())
var b = Box<Int>()
b.add(7)
print(b.size, b.first() ?? 0)
print(Person().greet(), Mode.b.label)
let acct = Savings()
acct.deposit(50)
acct.apply([1, 2])
acct.addInterest()
print(acct.shown, count())
