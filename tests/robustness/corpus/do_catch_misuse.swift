enum E: Error { case a, b(Int) }
func f() throws(E) {}
do { try f() } catch .c { }
do { try f() } catch let e as Int { print(e) }
do { } catch { }
do { try f() } catch E.b(let n) where n > "s" { }
let x = try! nothrow()
func nothrow() -> Int { 1 }
