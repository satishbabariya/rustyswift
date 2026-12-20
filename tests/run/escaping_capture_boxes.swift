// An escaping closure (stored, returned, or passed to an `@escaping` parameter) shares the
// variables it changes with the code that made it, as Swift's capture boxes do; so does a nested
// function used that way, and the local functions such a closure calls.

func makeCounter() -> () -> Int {
    var n = 0
    return { n += 1; return n }
}

func makeCounterPair() -> (increment: () -> Void, read: () -> Int) {
    var n = 0
    return ({ n += 1 }, { n })
}

struct Point { var x = 0; var y = 0
    mutating func shift(_ d: Int) { x += d; y += d } }

final class Button {
    var actions: [() -> Void] = []
    func onTap(_ f: @escaping () -> Void) { actions.append(f) }
    func tap() { for a in actions { a() } }
}

func bump(_ v: inout Int) { v += 100 }

func logger() -> (String) -> [String] {
    var lines: [String] = []
    return { s in lines.append(s); return lines }
}

func run() {
    let c1 = makeCounter(), c2 = makeCounter()
    print(c1(), c1(), c1(), c2(), c1(), c2())

    let (inc, read) = makeCounterPair()
    inc(); inc(); inc()
    print("pair", read())

    var taps = 0
    var names: [String] = []
    var p = Point()
    let b = Button()
    b.onTap { taps += 1 }
    b.onTap { names.append("t\(taps)") }
    b.onTap { p.shift(taps) }
    b.tap(); b.tap()
    print("taps", taps, names, p.x, p.y)
    taps += 10
    bump(&taps)
    b.tap()
    print("after", taps, names, p.x)

    // a closure with an inout parameter changes a shared variable
    var total = 0
    let addInto: (inout Int, Int) -> Void = { acc, v in acc += v; total += v }
    b.onTap { var t = 0; addInto(&t, 5); total += t }
    b.tap()
    print("total", total)

    let log = logger()
    _ = log("a")
    print(log("b"))

    // read after the closure runs, with a capture list copy
    var level = 1
    var snapshots: [() -> Int] = []
    snapshots.append { [level] in level }
    snapshots.append { level }
    level = 5
    print(snapshots.map { $0() })

    var fns: [() -> Int] = []
    for i in 1...3 {
        var acc = i
        fns.append { acc *= 2; return acc }
    }
    print(fns.map { $0() }, fns.map { $0() })

    var opt: Int? = nil
    var dict: [String: Int] = [:]
    let setters: [(Int) -> Void] = [{ opt = $0 }, { dict["k", default: 0] += $0 }]
    for s in setters { s(3); s(4) }
    print(opt ?? -1, dict)
}
run()
