// Swift's own `#` forms keep their meaning; those RustySwift does not have are errors (#427).
// error: `#selector` is not available in RustySwift
// error: it names an Objective-C method
// error: `#line` is Swift's, not a macro to call: write `#line` without parentheses
// error: Rust's `line!()` is `#std.line()`
// error: a Rust macro is called with parentheses: `#vec(…)`
// error: a `case` pattern is only an argument of a Rust macro
// error: `#Preview` is not available in RustySwift
// error: `#warning` takes one string literal
// error: stop here
// error: warning: careful
print(#selector(foo))
print(#line())
print(#vec)
print(case 1)
#Preview("x")
let m = "m"
#warning(m)
#warning("careful")
#error("stop here")
