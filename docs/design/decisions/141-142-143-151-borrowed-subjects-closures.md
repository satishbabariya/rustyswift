# #141, #142, #143, #151: tuple subjects, curried closures, `let` closures from generic functions, `opt!.member`

## #141: `switch (state, input)` in a method
**Decision.** In a `switch`/`if case` subject that is a tuple literal, an element that is a stored
property of a value-type `self` (`state` through implicit `self`, or `self.state`) is lowered as
`&self.state`. Match ergonomics then bind its payloads by reference (rebound through `Unref`), as
they do for `switch state`; the other elements are lowered as before (moved). Locals in a tuple
subject still move (unchanged).

## #142: a closure literal that returns a closure literal
**Decision.** Inside a closure literal, a function-typed result is an `Rc<dyn Fn>` (the result type
of a lowered function type is always the stored form), so the tail expression or `return` value is
lowered with boxing (`FnCtx::boxed_ret`), not as an unboxed `impl FnMut` the way a function's own
`return` is.

## #143: `let h = compose(f, g)` with a generic function-typed result
**Decision.** An unannotated `let` initialized by a call of a crate function whose declared result
is a function type is bound `let mut`, like other `impl FnMut` values (#40), also when the type
environment cannot type the call (generic result).

**Remaining in `117_composition_currying`.** `{ a in { b in f(a, b) } }` with a generic `A` moves
`a` into the inner `Fn` closure (Swift copies captured values), and calling the captured
`impl FnMut` `f` inside an `Fn` closure is not allowed; plus storing `@escaping` parameters (#113).

## #151: `opt!.member`
**Decision.** The receiver of a member access or method call that is `x!` of a stored optional
(a local or a field, not through a subscript, which already reads a copy) is read in place:
`(*x.as_ref().unwrap())`. A mutating call through such a chain (`best!.items.append(3)`) uses
`as_mut`, so it mutates the stored value instead of a moved-out copy. `x!` alone as a value still
moves (unchanged).
