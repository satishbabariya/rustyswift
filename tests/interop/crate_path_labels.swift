// Rust functions have no argument labels, so a call by crate path takes none.
// error: functions of Rust crates take no argument labels; remove `a:`
print(std.cmp.max(a: 1, b: 2))
