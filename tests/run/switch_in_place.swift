// A `switch` over an owned variable that is used again afterwards matches it in place: its
// bindings borrow, and only the ones that are moved are copied (not the whole value). An
// explicit `copy` lent to a `borrowing` parameter lends the value itself.
enum Shape {
    case named(String, [Int])
    case none
}

func describe(_ s: Shape) -> String {
    switch s {
    case .named(let n, let xs): return "\(n):\(xs.count)"
    case .none: return "none"
    }
}

func run() {
    let s = Shape.named("tri", [3, 4, 5])
    switch s {
    case .named(let n, let xs): print(n, xs)
    case .none: break
    }
    var names: [String] = []
    switch s {
    case .named(let n, _): names.append(n)
    case .none: break
    }
    print(names, describe(copy s))
    if case .named(let n, _) = s { print(n) }
    var t = Shape.none
    switch t {
    case .none: t = .named("sq", [])
    case .named: break
    }
    print(describe(t))
}
run()
