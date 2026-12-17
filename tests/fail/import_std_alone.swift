// `import std` alone names no module (#427); `alloc` is re-exported by `std`.
import std
import alloc.collections
// error: import a module of `std`, such as `import std.collections`
// error: `alloc` is re-exported by `std`: import `std.collections`
print(1)
