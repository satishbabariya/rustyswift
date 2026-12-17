// trap: Error raised at top level: bad(-2)
enum E: Error { case bad(Int) }
func f(_ x: Int) throws -> Int {
    if x < 0 { throw E.bad(x) }
    return x
}
print(try f(1))
print(try f(-2))
print("not reached")
