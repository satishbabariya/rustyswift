# A library's operators on its classes, used by a client (#346)

#413 lowers an operator on a class to a crate-local trait, `__TsOp_add<R>`, which every operator
function with a class operand implements. A use calls it: `crate::__TsOp_add::add(a, b)`. In a
client, `crate::` names the client's trait, but the library's operators implement the
library's trait. So a client's use of `Feed(kg: 2) + Feed(kg: 3)`, with `Feed` and its `+` from
a library, was an error.

**Decision.** The traits are carried the way #390 carries a class's `==`: by the name the
library's interface lets a client compute.
- The library emits its traits at its root as `pub trait __TsOp_add`, as before.
- In the client, `extern_op_crate` looks for the operator in the library's interface items.
  It accepts a `static func +` of the class, or a global `func +` with an operand of the class,
  with the same number of operands. When it finds one, the call is
  `::Herd::__TsOp_add::add(a, b)`.
- A client's own operator on a library class (`func - (a: Feed, b: Feed)` in the client) is not
  in the interface, so it stays on the client's trait, which the client implements.
- The rest is unchanged:
  - A subclass operand is lent as the declaring class (`__self_D`, which the library exports).
  - Literal operands take their types from the overloads.
  - `sorted(by: <)` is `{ $0 < $1 }`.

Test: `tests/modules/packages/Herd` (a class `Feed` with `+`, `*`, `+=`, prefix `-` and `<`, and
a global `+` on `Pen`) used by `HerdApp`, which also declares its own `-` on `Feed`.
