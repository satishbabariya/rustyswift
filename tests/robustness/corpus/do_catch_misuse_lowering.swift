// do_catch_misuse.swift with every line that has a syntax error removed, so the rest reaches the lowering
enum E: Error { case a, b(Int) }
func f() throws(E) {}
do { try f() } catch .c { }
do { } catch { }
do { try f() } catch E.b(let n) where n > "s" { }
let x = try! nothrow()
func nothrow() -> Int { 1 }
