# 371: recursive value types in Swift's words

A struct that stores itself (directly, or through `Optional`, a tuple, `ClosedRange<Self>` or
another struct), and an enum whose case holds itself without `indirect`, have infinite size.
RustySwift leaves the check to rustc (E0072, "recursive type `A` has infinite size"). The diagnostics
rewriter (`diagnostics/mod.rs`) now gives Swift's messages:
- struct: "value type 'A' cannot have a stored property that recursively contains it";
- enum: "recursive enum 'E' is not marked 'indirect'".

It tells the two apart from the declaration under the primary span. Each "recursive without
indirection" label becomes "this stored property contains 'A'" (or "this case's payload
contains 'E'"). rustc's `Box<…>` suggestion is replaced by a help in Swift terms: store the value in a
class or an array for a struct, or mark the enum (or the case) `indirect`.

As in Swift, `[Self]` and `Self?` inside a class are fine; rustc never reports them.
