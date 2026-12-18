// error: errors thrown from here are not handled because the enclosing catch is not exhaustive
enum E: Error { case a, b }
func g() {
    do {
        try [1].forEach { _ in throw E.b }
    } catch E.a {}
}
g()
