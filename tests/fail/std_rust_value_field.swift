// error: this is a field of a Rust value: give the value its type
import std.process.Command

let out = Command.new("echo").output().ok().unwrap()
print(out.status.success())
