// A closure that escapes (returned, stored, or passed to an `@escaping` parameter) captures a
// variable by reference: what it changes, the enclosing code sees, and the other way round.
// Two closures made by separate calls each have their own variable.

func makeCounter() -> () -> Int {
    var n = 0
    return { n += 1; return n }
}

final class Registry {
    var handlers: [() -> Void] = []
    func register(_ f: @escaping () -> Void) { handlers.append(f) }
    func runAll() { for h in handlers { h() } }
}

func setup(_ r: Registry) -> Int {
    var local = 10
    var total = 0
    r.register { local += 1; total += local }
    r.register { print("local", local) }
    r.runAll()
    print("after", local, total)
    local = 100
    r.runAll()
    return total
}

func nested() {
    // a nested function returned from a closure called at once
    var calls = 0
    let counted = { () -> (Int) -> Int in
        func f(_ x: Int) -> Int { calls += 1; return x }
        return f
    }()
    _ = counted(1)
    _ = counted(2)
    print("calls", calls)
    // a nested function returned by another one
    var hits = 0
    func g() -> () -> Void {
        func h() { hits += 1 }
        return h
    }
    let hh = g()
    hh()
    hh()
    print("hits", hits)
}

func addTen(_ v: inout Int) { v += 10 }

func inoutUse(_ r: Registry) {
    var score = 1
    r.register { score *= 2 }
    addTen(&score)
    r.runAll()
    let apply: (inout Int) -> Void = { $0 += 5 }
    apply(&score)
    print("score", score)
}

func pause() async -> Int { 1 }

func asyncUse(_ r: Registry) async -> Int {
    var seen = 0
    r.register { seen += 1 }
    seen += await pause()
    r.runAll()
    return seen
}

let a = makeCounter(), b = makeCounter()
print(a(), a(), a(), b(), a(), b())
print(setup(Registry()))
nested()
inoutUse(Registry())
print("async", await asyncUse(Registry()))
