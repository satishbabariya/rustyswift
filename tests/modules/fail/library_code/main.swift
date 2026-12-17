public func hello() -> String { "hello" }

// A library has no top-level code, not even in a file named main.swift.
// error-at: main.swift:6
// error: expressions are not allowed at the top level of a library
print(hello())
