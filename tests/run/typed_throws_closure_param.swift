// A `do` whose body only calls a closure parameter or local of type `() throws(E) -> T`
// catches an `E` in its catch-all clause, as Swift infers it (the conformance check against
// swiftc, tests/conformance/swift-verify.sh)
enum Fault: Error {
    case missing(String)
    case broken
}

func attempt<T>(_ body: () throws(Fault) -> T) -> T? {
    do {
        return try body()
    } catch {
        switch error {
        case .missing(let what): print("missing", what)
        case .broken: print("broken")
        }
    }
    return nil
}

func untyped(_ body: () throws -> Int) -> Int {
    do {
        return try body()
    } catch {
        print("untyped:", error)
        return -1
    }
}

print(attempt({ () throws(Fault) -> Int in 7 }) ?? 0)
print(attempt({ () throws(Fault) -> Int in throw .missing("key") }) ?? 0)
print(attempt({ () throws(Fault) -> String in throw .broken }) ?? "none")

let check: (Int) throws(Fault) -> Int = { n throws(Fault) in
    if n < 0 { throw .broken }
    return n * 2
}
for n in [3, -1] {
    do {
        print(try check(n))
    } catch {
        if case .broken = error { print("broken check") }
    }
}
print(untyped({ throw Fault.broken }))
