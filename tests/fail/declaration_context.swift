// Declarations in the wrong place, and a declaration missing its `:` or `=`: Swift's errors, at
// Swift's positions.
// error: declaration_context.swift:9:9
// error: initializers may only be declared within a type
// error: declaration_context.swift:11:5
// error: declaration is only valid at file scope
// error: declaration_context.swift:13:9
// error: found an unexpected second identifier in variable declaration; is there an accidental break?
    init(_ name: String) {}
struct S {
    extension Int {}
}
var st  Array<Int>()
print(st)
