// The help for a case pattern on an optional the compiler cannot see wraps the whole pattern:
// `.some(.minus)`, not `..some(minus)` (#317).
enum Token { case minus, plus }
let ts = [Token.minus]
func same<T>(_ x: T) -> T { x }
let m = ts.map { $0 }.last.map(same)
switch m {
case .minus: print("m")
default: print("d")
}
// error: case .some(.minus): print("m")
// not-error: ..some(
