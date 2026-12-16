// A stored property whose initializer's type cannot be inferred needs an annotation.
struct S {
    var n = std.cmp.max(1, 2)
}
print(S().n)
// error: cannot infer the type of stored property `n` from its initializer
// error: add a type annotation
