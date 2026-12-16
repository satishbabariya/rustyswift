# #116: closure types through generic calls

## Decision

- **Binding a generic callee's type parameters.** When a closure literal is passed to a generic function, the type parameters are bound from the other arguments' types, and an `inout` argument counts as its value's type. The closure's parameters are then written out: `twice(&label) { $0 + $0 }` with `label: String` gives `|__dollar0: String|`. Before, they were bound only from the call's expected result type.
- **Scoping of `$0`.** Each closure without named parameters starts without the enclosing closure's `$0` types. In `{ $0.map { $0 + 1 } }`, the inner `$0` is not the outer array.
- **`$0` as a named value in `+`.** For text (`+`) and array concatenation, `$0` is treated as a named value: copied on the left, borrowed on the right. So `$0 + $0` does not move it twice.
- **Plain field assignment in a class init.** `value = v` with an implicit `self` assigns the field's phase-1 local in place. Before, it targeted the copy that reads of it use, so it was rejected for a generic field type.

## Deviations

None from Swift. A closure argument whose parameter types cannot be bound from the other arguments is still left for rustc to infer.
