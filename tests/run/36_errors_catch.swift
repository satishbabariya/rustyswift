// catch patterns over untyped errors (#37), top-level try (#48), try covering a whole
// expression (#49), do/catch as a function's last statement (#64)
enum E: Error { case bad(Int), worse }
enum F: Error { case other(String) }

func f(_ x: Int) throws -> Int {
    if x < 0 { throw E.bad(x) }
    if x == 0 { throw E.worse }
    if x > 100 { throw F.other("big") }
    return x
}
func g(_ x: Int) throws(E) -> Int {
    if x < 0 { throw .bad(x) }
    return x * 2
}

for x in [-3, 0, 5, 500] {
    do {
        print(try f(x))
    } catch E.bad(let n) where n < -10 {
        print("very bad \(n)")
    } catch E.bad(let n) {
        print("bad \(n)")
    } catch F.other(let s) {
        print("other \(s)")
    } catch {
        print("caught \(error)")
    }
}

// typed throws: an exhaustive catch needs no catch-all
do {
    _ = try g(-1)
} catch .bad(let n) {
    print("typed bad \(n)")
} catch .worse {
    print("worse")
}

// a catch that does not match rethrows to the enclosing function
func wrapper(_ x: Int) throws -> String {
    do {
        return String(try f(x))
    } catch E.worse {
        return "zero"
    }
}
do {
    print(try wrapper(0))
    print(try wrapper(-1))
} catch {
    print("outer \(error)")
}

// do/catch as the last statement, every branch returns
func h(_ x: Int) -> Int {
    do {
        return try g(x)
    } catch {
        return -1
    }
}
print(h(4), h(-4))

func k(_ x: Int) -> String {
    do {
        let v = try f(x)
        return "ok \(v)"
    } catch E.bad(let n) {
        return "bad \(n)"
    } catch {
        return "error"
    }
}
print(k(1), k(-2), k(0))

// try covers the whole expression
print(try! g(2) == 4)
print(try! g(1) + g(2))
let both = try? g(1) + g(-1)
print(both == nil)
print(try? g(3) + g(4))

// top-level try
print(try f(7))
let t = try g(10) + 1
print(t)
