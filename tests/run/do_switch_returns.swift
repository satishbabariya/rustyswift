// A `do` body that ends in a `switch` (or an `if`/`else`) every branch of which returns, in a
// function with a result and no `return` after the `do`/`catch`, including an async method of
// an actor.
enum Failure: Error { case bad(Int) }
enum Shape { case circle(Int), square(Int), none }
func check(_ x: Int) throws -> Int {
    if x < 0 { throw Failure.bad(x) }
    return x
}
func describe(_ s: Shape) -> String {
    do {
        switch s {
        case .circle(let r):
            return "circle \(try check(r))"
        case .square(let w):
            if w > 10 {
                return "big square \(try check(w))"
            } else {
                return "square \(try check(w))"
            }
        case .none:
            return "none"
        }
    } catch let e as Failure {
        return "failure \(e)"
    } catch {
        fatalError("unexpected \(error)")
    }
}
func sign(_ x: Int) -> Int {
    do {
        if try check(x) > 0 {
            return 1
        } else {
            return 0
        }
    } catch {
        return -1
    }
}
actor Counter {
    var n = 0
    func bump(_ s: Shape) async -> String {
        n += 1
        do {
            switch s {
            case .circle(let r): return "c\(try check(r))"
            default: return "other"
            }
        } catch {
            return "err \(n)"
        }
    }
}
print(describe(.circle(2)), describe(.square(12)), describe(.square(3)), describe(.circle(-1)), describe(.none))
print(sign(5), sign(0), sign(-5))
let c = Counter()
print(await c.bump(.circle(1)), await c.bump(.none), await c.bump(.circle(-2)))
