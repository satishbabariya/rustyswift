# #136, #146, #147: `try` over implicit-self calls, evaluation order of assignments

## #146: `try -eval(3)`, `while try eval(n) < 2` in a method
**Decision.** `try` covers the whole expression to its right. A method called through implicit
`self` now counts as a known throwing call, as a free function or a `recv.method()` call already
did.

**Lowering.** When it finds a bare-name callee that names a method of the enclosing type,
`contains_known_throwing` looks up that method on `Self`. If the method throws, the call gets the
`?` itself (`-(self.eval(3)?)`), not the operator's result.

## #147: `memory[0] = pop()`, `out.append(pop())` in a `mutating` method
**Decision.** Swift evaluates the right-hand side (and a mutating call's arguments) before the
write access to `self` begins.

**Lowering.** `expr_mentions` treats a call of a lower-case bare name as a possible read of
`self`. The existing hoisting then binds the index and the value (or the arguments) to locals
before the mutable borrow. A free function call in that position is hoisted too, which does not
change the order of evaluation.

## #136: `runs[runs.count - 1].count += 1`
**Decision.** The subscript indices on the spine of an assignment target are evaluated before the
access begins, also when the subscript is inside a member access.

**Lowering.** A target that is a member access whose spine holds a subscript with a computed index
goes through `hoist_indices`: `let __h = runs.count - 1;`, then `runs[__h].count += 1`.
A direct `xs[xs.count - 1] += 1` was already hoisted (#105).

**Deviations.** None.
