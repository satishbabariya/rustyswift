// Importing a std item that has a Swift core name is an error (#427): call it by its path.
import std.mem.swap
// error: `swap` is a Swift core name; call `std.mem.swap` by its path instead
var a = 1
var b = 2
std.mem.swap(&a, &b)
