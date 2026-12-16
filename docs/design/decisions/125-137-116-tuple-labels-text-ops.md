# Tuple labels through results; tuple comparisons; text `+`/`+=` (#125, #137, #116)

**Tuple labels (#125).**
- A call of a generic crate function has a known type when the arguments bind every type parameter
  its return type mentions (`tyenv::generic_ret_of`, via `bind_assoc`). `minMax([3, 1])!.min` is
  then `.0`.
- A labeled-tuple member used as a place (the base of a subscript, `g.paths(from: a).dist[k]`) is
  `.N`, before the crate-wide field fallback, which used to pick any struct's field of that name.
- `xs.enumerated()` on an Array is typed `[(offset: Int, element: T)]`, so `for (i, r) in
  rows.enumerated()` types `r`.
- The closure parameters of standard-library methods on an Array of labeled tuples are typed as the
  element, like Arrays of class references (`Lcx::closure_param_hint`): `rows.map { $0.name }`.

**Tuple comparisons (#137).** `(a.team, a.n) < (b.team, b.n)`, with two tuple literals of one
arity, compares element pairs that are places on both sides (names, members, subscripts, members of
`$0`) through borrows: `Cmp(&(&a.team, a.n), &(&b.team, b.n))`. Swift compares copies. Rust's
tuple `PartialOrd` over `&String` gives the same order without moving out of a borrowed closure
parameter. Text inside such a tuple is compared byte-wise, as it already was for tuples.

**Text concatenation (#116).**
- `uppercased()`/`lowercased()` with no arguments are typed `String` even when the receiver's type is
  unknown (`w.prefix(1).uppercased()`), unless a crate method has that name. The `+` then lowers
  as `a + &b`.
- `x += v`, with a text value and a target whose type is unknown or a type parameter (a generic
  class's `T`), is `x += &v`.
- Not covered yet: `$0 + $0` inside a closure passed for a generic `(T) -> T` where the caller binds
  `T = String` (`110_inout_nested`). That needs the closure's parameter types bound from the
  call's other arguments.
