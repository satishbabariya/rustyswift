// A nested function that a task calls (directly or through another nested function) owns
// copies of what it captures, so the task can outlive the function's locals; a variable it
// changes stays shared with the rest of the function.
final class Box { var n = 0 }

func shared() async {
    let x = 5
    var count = 0
    let b = Box()
    func show() { print("show", x, b.n) }
    func bump() -> Int { count += 1; return count }
    let t = Task { show(); return 7 }
    print(await t.value)
    show()
    b.n = 3
    show()
    print(bump(), bump(), count)
}

func chained() async -> String {
    let label = "n"
    let x = 5
    func describe() -> String { "\(label)=\(x)" }
    func twice() -> String { describe() + "," + describe() }
    let t = Task.detached { twice() }
    return await t.value + ";" + twice()
}

func grouped() async -> [Int] {
    let base = 10
    func scaled(_ k: Int) -> Int { base * k }
    return await withTaskGroup(of: Int.self) { g in
        for k in 1...3 { g.addTask { scaled(k) } }
        var out: [Int] = []
        for await v in g { out.append(v) }
        return out.sorted()
    }
}

await shared()
print(await chained())
print(await grouped())
