// #255: a deferred `let` initialized in a do whose catches all leave the scope.
// #260: a generic error enum, thrown with typed throws and caught by case.

enum LoadError: Error {
    case bad(String)
}

func load(_ ok: Bool) throws(LoadError) -> [Int] {
    if !ok { throw LoadError.bad("bad input") }
    return [1, 2]
}

func first(_ ok: Bool) -> Int {
    let xs: [Int]
    do {
        xs = try load(ok)
    } catch {
        print("error:", error)
        return -1
    }
    return xs[0]
}

print(first(true), first(false))

func checked(_ ok: Bool) -> String {
    let s: String
    let n: Int
    do {
        n = try load(ok).count
        s = "loaded"
    } catch LoadError.bad(let why) {
        fatalError(why)
    }
    return "\(s) \(n)"
}
print(checked(true))

enum GraphError<Node>: Error {
    case cycle([Node])
    case missing(Node)
}

func find(_ n: Int, in xs: [Int]) throws(GraphError<Int>) -> Int {
    if n < 0 { throw GraphError.cycle([n, -n, n]) }
    guard let i = xs.firstIndex(of: n) else { throw GraphError.missing(n) }
    return i
}

for n in [3, 7, -1] {
    do {
        print("found at", try find(n, in: [1, 2, 3]))
    } catch GraphError.missing(let m) {
        print("missing", m)
    } catch GraphError.cycle(let path) {
        print("cycle", path)
    }
}

func named() throws(GraphError<String>) {
    throw GraphError.missing("ghost")
}
do {
    try named()
} catch {
    print("any:", error)
}
