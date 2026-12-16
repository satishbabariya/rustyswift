// #113: closures between parameter, return and stored forms
final class Button {
    var handlers: [(String) -> Void] = []
    func onTap(_ h: @escaping (String) -> Void) {
        handlers.append(h)
    }
}

final class Pipeline {
    var transform: ((Int) -> Int)? = nil
}

func makeDoubler() -> (Int) -> Int {
    return { $0 * 2 }
}

func makeCounter() -> () -> Int {
    var n = 0
    return {
        n += 1
        return n
    }
}

typealias Comparator<T> = (T, T) -> Bool

func descending<T: Comparable>() -> Comparator<T> {
    return { $0 > $1 }
}

func by<T, K: Comparable>(_ key: @escaping (T) -> K) -> Comparator<T> {
    return { key($0) < key($1) }
}

func reversed<T>(_ c: @escaping Comparator<T>) -> Comparator<T> {
    return { c($1, $0) }
}

struct Person {
    let name: String
    let age: Int
}

struct Report {
    var keep: (Person) -> Bool
    var order: Comparator<Person>
    func run(_ people: [Person]) -> [String] {
        people.filter(keep).sorted(by: order).map { $0.name }
    }
}

struct Bus {
    var handlers: [String: [(Int) -> String]] = [:]
    mutating func on(_ name: String, _ h: @escaping (Int) -> String) {
        handlers[name, default: []].append(h)
    }
}

func run() {
    let b = Button()
    b.onTap { print("tapped \($0)") }
    let prefix = "second"
    b.onTap { print("\(prefix) \($0)") }
    for h in b.handlers { h("ok") }

    let p = Pipeline()
    p.transform = makeDoubler()
    print(p.transform!(21))

    // a stored counter keeps its state and is shared
    var counters: [() -> Int] = []
    counters.append(makeCounter())
    let c0 = counters[0]
    print(counters[0](), c0(), counters[0]())

    let byLength: (String, String) -> Bool = { $0.count < $1.count }
    print(["ccc", "a", "bb"].sorted(by: byLength), ["ccc", "a", "bb"].min(by: byLength)!)
    print([3, 1, 2].sorted(by: descending()))

    let people = [Person(name: "ann", age: 34), Person(name: "bob", age: 45), Person(name: "cy", age: 29)]
    let oldestFirst = reversed(by { (x: Person) in x.age })
    print(people.sorted(by: oldestFirst).map { $0.name })
    print(people.sorted(by: oldestFirst).count)
    let r = Report(keep: { $0.age > 30 }, order: by { $0.name })
    print(r.run(copy people))
    let r2 = Report(keep: { _ in true }, order: oldestFirst)
    print(r2.run(copy people))

    var bus = Bus()
    bus.on("tick") { "tick \($0)" }
    let stored: (Int) -> String = { "stored \($0)" }
    bus.on("tick", stored)
    bus.on("tick", stored)
    print(bus.handlers["tick"]!.map { $0(3) })
}
run()
