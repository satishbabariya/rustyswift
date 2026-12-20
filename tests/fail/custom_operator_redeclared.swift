// A custom operator's function is named `__opp_plus_slash_minus` in Rust: errors say `+/-`.
// error: invalid redeclaration of `+/-(_:)`
// not-error: __op
prefix operator +/-
prefix func +/- (x: Int) -> Int { -x }
prefix func +/- (x: Int) -> Int { x }
print(+/-3)
