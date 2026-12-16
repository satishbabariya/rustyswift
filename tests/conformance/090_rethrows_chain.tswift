// rethrows chains: a rethrowing function calls another, non-throwing closures need no `try`,
// throwing closures and functions propagate through two levels.
enum StepError: Error {
    case bad(Int)
}

func applyAll(_ xs: [Int], _ f: (Int) throws -> Int) rethrows -> [Int] {
    var out: [Int] = []
    for x in xs {
        out.append(try f(x))
    }
    return out
}

func twice(_ xs: [Int], _ f: (Int) throws -> Int) rethrows -> [Int] {
    let once = try applyAll(xs, f)
    return try applyAll(once, f)
}

func firstWhere(_ xs: [Int], _ pred: (Int) throws -> Bool) rethrows -> Int? {
    for x in xs {
        if try pred(x) {
            return x
        }
    }
    return nil
}

func check(_ x: Int) throws -> Int {
    if x > 50 {
        throw StepError.bad(x)
    }
    return x * 3
}

print(twice([1, 2, 3]) { $0 + 1 })
print(firstWhere([4, 7, 10]) { $0 % 7 == 0 }!)
do {
    print(try twice([1, 2], check))
    print(try twice([5, 20], check))
    print("not reached")
} catch StepError.bad(let v) {
    print("bad", v)
}
do {
    let r = try twice([2, 3]) { x in
        if x == 9 {
            throw StepError.bad(-x)
        }
        return x * x
    }
    print(r)
} catch {
    print("error:", error)
}
let found = try? firstWhere([1, 2, 3]) { x in
    if x == 2 {
        throw StepError.bad(2)
    }
    return false
}
print(found == nil)
print(try! firstWhere([1, 40]) { try check($0) > 100 }!)
