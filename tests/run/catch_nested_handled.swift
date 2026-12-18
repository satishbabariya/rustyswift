enum E: Error { case a, b }
func f() throws { throw E.a }
func h() throws(E) { throw .a }
func g() {
    do {
        do { try f() } catch {}
        try h()
    } catch E.a {
        print("a")
    } catch E.b {
        print("b")
    }
}
g()
