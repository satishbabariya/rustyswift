// error: 'lazy' cannot be used on a let
// error: cannot infer the type of lazy property `b` from its initializer
// error: `lazy` is only supported on a stored property of a struct or class
struct S {
    lazy let a = 1
    lazy var b = [1, 2].map { $0 }
}
lazy var g = 1
print(S())
