// A Rust method that takes `&mut String` gets a Swift `inout` argument, `&buf`: a value is never
// lent mutably without it (#427)
import std.io.Read
import std.fs.File
var buf = String.new()
var file = File.open("/dev/null").unwrap()
print(file.read_to_string(buf))
// error: expected `inout String`, found `String`
// error: this function changes it: pass `&buf` (an `inout` argument)
// not-error: declare it with `var`
