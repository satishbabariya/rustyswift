// Optionals: binding, coalescing, map/flatMap, assignment, switch.
func lookup(_ id: Int) -> String? {
    if id == 1 { return "one" }
    if id == 2 { return "two" }
    return nil
}

func describe(_ v: Int?) -> String {
    guard let v = v else { return "nothing" }
    return "value \(v)"
}

// Ownership: `!`, `??` and `map` consume an Optional in rustyswift, so the program says `copy` (valid Swift 5.9+ on locals).
func run() {
    let a = lookup(1)
    let b = lookup(5)
    print(a)
    print(b)
    print((copy a)!)
    print((copy a) ?? "none", (copy b) ?? "none")
    if let name = lookup(2) {
        print("found \(name)")
    }
    if let x = lookup(3) {
        print(x)
    } else {
        print("no 3")
    }
    let n: Int? = 41
    print(n.map { $0 + 1 })
    print((copy b).map { $0.count })
    let s: String? = "17"
    let parsed = s.flatMap { Int($0) }
    print(parsed)
    print(n != nil, b == nil)
    var maybe: Int? = nil
    print(maybe)
    maybe = 3
    print(maybe)
    if let m = maybe, m > 2, let p = parsed {
        print(m + p)
    }
    print(describe(nil), describe(8))
    switch maybe {
    case .some(let v):
        print("some \(v)")
    case .none:
        print("none")
    }
}

run()
