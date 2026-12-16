// A `switch` over an optional that misses `nil` names Optional's case in Swift's spelling (#317).
enum E { case a, b }
let x: E? = .a
switch x {
case .a: print("a")
case .b: print("b")
}
// error: `.none` not covered
// not-error: `None`
