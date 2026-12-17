// rethrows and throwing closures.
enum E: Error {
    case bad(Int)
}

func applyAll(_ xs: [Int], _ f: (Int) throws -> Int) rethrows -> [Int] {
    var out: [Int] = []
    for x in xs {
        out.append(try f(x))
    }
    return out
}

print(applyAll([1, 2, 3]) { $0 * 2 })
do {
    let r = try applyAll([1, 5, 3]) { x in
        if x > 4 { throw E.bad(x) }
        return x
    }
    print(r)
} catch E.bad(let v) {
    print("bad value \(v)")
} catch {
    print("?")
}

func attempt(_ f: () throws -> String) -> String {
    do {
        return try f()
    } catch {
        return "failed: \(error)"
    }
}
print(attempt { "fine" })
print(attempt { throw E.bad(9) })
