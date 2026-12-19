// A computed property a class-only protocol's extension adds (its own setter), a parenthesized
// dictionary lookup cast, and a stored closure that shadows a variable it would capture.
protocol Account: AnyObject { var balance: Double { get set } }
extension Account {
    var adjusted: Double { get { balance * 2 } set { balance = newValue / 2 } }
}
class C: Account { var balance = 1.0 }
final class S: C { func hi() -> String { "hi" } }
var a: Account = C()
a.adjusted = 10
a.adjusted += 2
a.balance += 1
print(a.balance)
let d: [String: Account] = ["s": S()]
print(((d["s"]) as? S)?.hi() ?? "none", (d["s"]) is S)
func make() -> [() -> Int] {
    var rx = [1, 2]
    var fs: [() -> Int] = []
    fs.append { var rx = 0; rx += 1; return rx }
    rx.append(3)
    return fs
}
print(make()[0]())
// a change before a nested declaration of the same name is the capture's
func makeCounter() -> [() -> Int] {
    var n = 0
    var fs: [() -> Int] = []
    fs.append {
        n += 1
        for n in [99] { print(n) }
        return n
    }
    return fs
}
let counters = makeCounter()
print(counters[0](), counters[0]())
