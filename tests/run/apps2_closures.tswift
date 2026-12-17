// Closures in the round-2 apps: function-typed properties called like methods, protocol
// requirements met by stored closures, returned closures, trailing closures after defaults,
// and `borrowing` parameters given an object or a non-optional value

struct Event { let topic: String; let amount: Int }

protocol Listener {
    var name: String { get }
    var accepts: (Event) -> Bool { get }
    var handle: (Event) -> String { get }
}

// the requirements met by stored closures
struct ClosureListener: Listener {
    let name: String
    let accepts: (Event) -> Bool
    let handle: (Event) -> String
}

// and by computed properties returning closures
struct Big: Listener {
    let limit: Int
    var name: String { "big>\(limit)" }
    var accepts: (Event) -> Bool {
        let limit = limit
        return { $0.amount > limit }
    }
    var handle: (Event) -> String { { "BIG \($0.topic) \($0.amount)" } }
}

let listeners: [any Listener] = [
    ClosureListener(name: "pay", accepts: { $0.topic == "pay" }, handle: { "paid \($0.amount)" }),
    Big(limit: 50),
]
let events = [Event(topic: "pay", amount: 10), Event(topic: "refund", amount: 80), Event(topic: "pay", amount: 99)]
for e in borrow events {
    for l in borrow listeners where l.accepts(copy e) {
        print(l.name, l.handle(copy e))
    }
}

func fire(_ l: any Listener, _ e: Event) -> String? {
    l.accepts(copy e) ? l.handle(e) : nil
}
print(fire(Big(limit: 5), Event(topic: "x", amount: 6)) ?? "-", fire(Big(limit: 5), Event(topic: "x", amount: 1)) ?? "-")

// a closure returned from a function, its parameter type taken from the result type
func threshold(_ n: Int) -> (Event) -> Bool {
    return { e in e.amount >= n }
}
let atLeast20 = threshold(20)
print(events.filter(atLeast20).map { $0.amount })

// a trailing closure after a defaulted parameter goes to the last closure parameter
func run(_ label: String, times: Int = 1, separator: String = "-", _ body: (Int) -> String) -> String {
    (0..<times).map { body($0) }.joined(separator: separator)
}
print(run("a") { "x\($0)" }, run("b", times: 3) { "y\($0)" })

// `borrowing` parameters given a non-optional value or a concrete object
final class Env {
    let name: String
    let parent: Env?
    init(_ name: String, parent: Env? = nil) { self.name = name; self.parent = parent }
}
func depth(_ env: borrowing Env?) -> Int {
    guard let e = copy env else { return 0 }
    return 1 + depth(e.parent)
}
let root = Env("root")
let child = Env("child", parent: copy root)
print(depth(child), depth(root), depth(nil))

protocol Visitor: AnyObject { func visit(_ n: Int) -> String }
final class Printer: Visitor { func visit(_ n: Int) -> String { "<\(n)>" } }
func walk(_ xs: [Int], _ v: borrowing any Visitor) -> String { xs.map { v.visit($0) }.joined() }
let p = Printer()
print(walk([1, 2], p), walk([3], p))

func tally(_ words: [String], skipping: borrowing Set<String> = []) -> Int {
    words.filter { !skipping.contains($0) }.count
}
print(tally(["a", "b", "a"]), tally(["a", "b", "a"], skipping: ["a"]))
