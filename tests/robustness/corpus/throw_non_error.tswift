func f() throws { throw 42 }
func g() throws(String) { throw "x" }
struct NotErr {}
func h() throws(NotErr) { throw NotErr() }
do { try h() } catch .bad { }
