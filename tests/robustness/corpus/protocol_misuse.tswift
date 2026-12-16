protocol P { func f() -> Int; associatedtype Item }
struct S: P {}
struct T: P { func f() -> String { "" } }
func g(_ x: P) {}
func h(_ x: any P) -> some P { x }
let p: P = S()
protocol Q: Q {}
extension Int: P { func f() -> Int { 1 } }
