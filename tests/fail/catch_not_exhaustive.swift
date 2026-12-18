// error: errors thrown from here are not handled because the enclosing catch is not exhaustive
enum E: Error { case a, b }
func f() throws { throw E.a }
func g() {
    do {
        try f()
    } catch E.a {
        print("a")
    }
}
g()
