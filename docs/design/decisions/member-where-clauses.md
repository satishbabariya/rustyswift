# A member's own `where` clause on its type's parameters

**Decision.** A method, initializer, subscript or static method of a generic type, or of an
extension (a protocol extension too), may have its own `where` clause on the type's parameters,
as SE-0267 allows: `struct Pair<First, Second> { func same() -> Bool where First == Second,
First: Equatable }`, `extension Array { func total() -> Int where Element == Int }`. The member
exists for the instantiations that meet the clause, as in Swift.

**Lowering.** `member_where.rs`, a pass over the Swift AST before `same_type.rs`:

- A member whose clause has a same-type requirement that does not mention its own generic
  parameters, or a subscript with any such requirement, moves into a new extension of its type
  whose `where` clause is the extension's own (if it was in one) plus those requirements. The
  requirements on the member's own parameters stay on it. The constrained-extension path then
  lowers it: `same_type.rs` puts `First` for `Second`, and the lowering implements it for
  `Pair<First, First>` (`impl<First> Pair<First, First>`), or as an extension trait implemented
  for `Vec<i64>`. A subscript in a constrained extension gets its `SubscriptGet`/`SubscriptSet`
  impls under the extension's requirements (they were missing before for any constrained
  extension).
- A conformance requirement alone on a method or an initializer (`where First: Hashable`) stays a
  Rust `where` clause on the method; it needs no move.
- A struct whose own body declared the moved initializer keeps no memberwise initializer, as in
  Swift: the struct is marked `@_bodyInit` for the index.
- Same-type extensions now also work for classes without a superclass or subclasses (`impl
  Box<i64>`), and an initializer in a same-type extension types its field locals with the fixed
  types; the bare type name in such an extension (`-> Pair`) is the type with the fixed arguments.

**Diagnostics.** A call whose receiver does not meet the clause reads as Swift's: "instance method
`same()` requires the types `Int` and `String` be equivalent", "initializer `init(both:)` …",
"subscript requires …", "instance method `d()` requires that `NE` conform to `Equatable`". The
emitter (`diagnostics/mod.rs`, `member_requirement`) reads them from rustc's E0599 ("no method
named … found for `Pair<Int, String>`" with "the method was found for `Pair<First, First>`", or
"its trait bounds were not satisfied") and E0277 ("required by a bound in `Pair::d`"); the
parameter names come from the type's declaration, the argument labels from the call.

A protocol requirement cannot be satisfied by a member with such a clause, as in Swift:
`member_where::check_witnesses` reports "type `Box<T>` does not conform to protocol `Measured`"
before lowering, unless a protocol extension gives the requirement a default.

**Not supported.** An initializer of a class with a same-type clause (its storage is set in the
class), and a same-type clause on a member of a class with a superclass or subclasses (a
conditional extension of such a class is not supported). A computed property cannot have a
`where` clause in Swift either.
