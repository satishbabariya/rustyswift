# #115: extensions with `where` clauses

## Decision

- A conditional extension of a generic class lowers to its own `impl<…> C<…> where …` block, next
  to the inherent impl. The class's type parameters get the same `'static` bounds as in the
  inherent impl. A conditional class extension that adds conformances is an error.
- A conditional extension of a struct or enum that only adds `Equatable` or `Hashable` and has no
  members is treated as a conformance. The derive gives the conditional impl, because Rust
  derives bound every type parameter by the derived trait. This matches Swift whenever the
  `where` clause names every type parameter, which is the usual form.
- A protocol extension with a `where` clause lowers its members as default methods of the
  protocol trait, with the clause's predicates (`Self::Item: Ord`) appended to each method's own
  `where` clause. Such a method exists only for conforming types that satisfy the predicates.

## Deviations

- A conditional default for a protocol requirement (a member that the protocol itself declares)
  is an error: Rust cannot give a trait method a default body that only applies under extra
  bounds without specialization.
- A conditional Equatable/Hashable conformance whose `where` clause leaves some type parameter
  unconstrained still requires that parameter to be Equatable/Hashable (the derive bounds all of
  them).
- Same-type requirements (`where Element == String`) remain unsupported.
