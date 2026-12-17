// error: value type 'A' cannot have a stored property that recursively contains it
// error: recursive enum 'Tree' is not marked 'indirect'
// error: recursive_value_type.swift:6
// A struct that stores itself (here through `B` and an optional) and an enum whose case holds
// itself without `indirect` get Swift's messages, not rustc's E0072 (#371).
struct A { var b: B? }
struct B { var a: A }
enum Tree { case leaf
    case node(Tree, Int) }
print(1)
