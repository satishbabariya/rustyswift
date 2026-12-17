// error: cannot assign to value: `x` is a `let` constant
// error: change `let` to `var` to make it mutable
// error: var x = 5
// error: cannot mutate `xs`: it is a `let` constant
// error: var xs = [1, 2]
// not-error: let mut
// not-error: mut x
// not-error: immutable variable
// not-error: rustc --explain
let x = 5
x = 6
print(x)
let xs = [1, 2]
xs.append(3)
