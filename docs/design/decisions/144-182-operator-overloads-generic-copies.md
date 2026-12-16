# #144, #182: operator overloads by operand type; generic values passed to the standard library

## #144: `static func * (V, Int)`, `* (Int, V)` and `* (V, V)` on one type
**Decision.** Each overload of an operator is its own body function and its own Rust operator
impl. Overloads differ by operand types, which the trait impls already encode
(`Mul<i64> for V`, `Mul<V> for i64`, `Mul<V> for V`).

**Lowering.**
- The first body function of an operator on a type keeps its name (`V::ts_op_mul`). Later ones
  are numbered in declaration order (`ts_op_mul_1`, `ts_op_mul_2`; `Lcx::op_fn_names`). Each
  trait impl calls its own body.
- A closure passed to a standard-library method on an array of a crate value type gets the
  element type for its parameters (`path.map { $0 * $0 }`). The user-operator check then finds
  the operator function. A `$0` operand of a user operator is cloned, like a named operand, so
  `$0 * $0` does not move it twice.

## #182: `out.append(x)` with `x: T`
**Decision.** A standard-library call never consumes its arguments, as in Swift. A named value
whose type is a generic parameter is copied, like a named non-`Copy` value (`T` carries an
implicit `Clone` bound).

**Lowering.**
- `foreign_copy` clones a named argument whose type is a generic parameter.
- Inside a generic enum's own methods, a payload binding whose declared type mentions the enum's
  generic parameters is typed (`case let .node(l, x, r)` gives `x: T`), from the new
  `CaseInfo::declared_payload_types`. Outside the enum such payloads stay untyped, as before.

**Deviations.** None. The copies are `Clone` calls.
