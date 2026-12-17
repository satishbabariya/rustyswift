// Foundation's `String(format:)` was removed (#427); the error names the Rust format spec form.
let x = 1.5
print(String(format: "%.2f", x))
// error: `String(format:)` is Foundation and is not available
