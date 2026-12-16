enum E: Error { case bad }
func f() throws -> Int { throw E.bad }
func g() throws(E) -> Int { throw .bad }
let a = f()
let b = g()
func h() -> Int { try f() }
print(try f())
let c = try? g() + f()
do { print(1) } catch { print(error) }
throw E.bad
