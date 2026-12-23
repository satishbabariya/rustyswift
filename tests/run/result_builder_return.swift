// warning: application of result builder 'Lines' disabled by explicit 'return' statement
// An explicit `return` turns a result builder off, as in Swift: a function marked with the
// builder gets a warning and is an ordinary function; a builder closure with a `return` is an
// ordinary closure.
@resultBuilder
enum Lines {
    static func buildBlock(_ parts: String...) -> [String] { parts }
}

@Lines func greeting(_ name: String) -> [String] {
    return ["hello", name]
}

func lines(@Lines _ f: () -> [String]) -> [String] { f() }

print(greeting("you"))
print(lines {
    let xs = ["x", "y"]
    return xs.reversed()
})
print(lines {
    "built"
    "by the builder"
})
