// A closure read from a protocol's function-typed property, or from a computed one, kept by an
// escaping closure, stored, or returned (#395); `copy` of an `@escaping` parameter (#396)
protocol Filter {
    var name: String { get }
    var accepts: (Int) -> Bool { get }
}
struct Even: Filter {
    let name = "even"
    let accepts: (Int) -> Bool = { $0 % 2 == 0 }
}
struct Above: Filter {
    let limit: Int
    var name: String { "above \(limit)" }
    var accepts: (Int) -> Bool {
        let limit = limit
        return { $0 > limit }
    }
}
struct Custom: Filter {
    let name: String
    let accepts: (Int) -> Bool
    init(_ name: String, _ accepts: @escaping (Int) -> Bool) {
        self.name = name
        self.accepts = accepts
    }
}
extension Filter {
    func and(_ other: any Filter) -> (Int) -> Bool {
        let a = accepts
        let b = other.accepts
        return { a($0) && b($0) }
    }
    func negated() -> (Int) -> Bool {
        let a = accepts
        return { !a($0) }
    }
    // the property itself, passed on to a stored closure
    func renamed(_ name: String) -> Custom {
        Custom(name, accepts)
    }
}
func keep(_ f: any Filter) -> (Int) -> Bool {
    f.accepts
}
func keepNegated<F: Filter>(_ f: F) -> (Int) -> Bool {
    return f.negated()
}
func show(_ k: (Int) -> Bool) -> [Int] {
    (0..<8).filter { k($0) }
}

let fs: [any Filter] = [Even(), Above(limit: 3)]
var kept: [(Int) -> Bool] = []
for f in borrow fs {
    kept.append(f.accepts)
    kept.append(f.negated())
}
kept.append(fs[0].and(Above(limit: 5)))
kept.append(keep(Above(limit: 1)))
kept.append(keepNegated(Even()))
for k in borrow kept {
    print(show(k))
}
let r = Above(limit: 6).renamed("six+")
print(r.name, show(r.accepts))
let temp = Above(limit: 4).accepts
print(show(temp))

// `copy` of an escaping parameter: a second reference to the same closure
func twice(_ change: @escaping (Int) -> Int) -> (Int) -> Int {
    let first = copy change
    return { change(first($0)) }
}
print(twice { $0 + 3 }(1), twice { $0 * 2 }(5))
