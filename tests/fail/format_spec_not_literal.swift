// A format must be a string literal holding a Rust format spec without braces (#427).
let x = 1.5
let f = ".2"
print(String(x, format: f))
print("\(x, format: "{:.2}")")
print("\(x, format: ".2q")")
// error: the format must be a string literal
// error: a format is a Rust format spec without braces
