// A Rust macro that does not exist, by name and by path (#427).
// error: cannot find Rust macro `#nosuch` in this scope
// error: cannot find `also_missing` in `std`
// error: 2 positional arguments in format string, but there is 1 argument
// not-error: cannot find macro
let x = 5
#nosuch(1, 2)
#std.also_missing()
#println("{} {}", x)
