// A crate macro that is not imported (#427).
// error: cannot find Rust macro `#json` in this scope
// not-error: cannot find macro
let v = #json(1)
print(v)
