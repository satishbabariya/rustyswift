// error: this is a field of a Rust value: give the value its type
import std.process.Command

let out = try Command.new("echo").output()
print(out.status.success())
