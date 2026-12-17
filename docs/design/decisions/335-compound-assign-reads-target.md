# 335: a compound assignment whose right side reads the target

`ws[0] += ws[1]`, `s += s` and `grid[0] += grid[1]` are valid Swift. Swift evaluates the right
side before the inout access to the target begins.

RustySwift lowered these to an overloaded compound assignment:
`(*ts_at_mut(&mut ws, 0)) += &ts_get(&ws, 1)` for `String`'s `AddAssign<&str>`, or
`ts_concat_assign(&mut grid[0], &grid[1])` for arrays. Rust takes the target's `&mut` first, so
reading the target on the right side was E0502. A primitive `+=` (`ns[0] += ns[1]` on `Int`s)
already worked: Rust evaluates a primitive's right side first.

**Now.** When the right side mentions the target's root, the right side is bound to a fresh
local before the assignment. The root is:

- the variable, for a place rooted at a local;
- otherwise every name on the path, plus `self`.

If the lowered right side is a borrow (`&x`), it is bound as a copy, `let __h = Clone::clone(&x)`,
and `&__h` is used. That way nothing stays borrowed from the target.

**Evaluation order** stays Swift's. Indices of the target that are not plain names or literals
were already bound before the right side (#105, #136), so the order is: index, then value, then
access. A right side that does not read the target is lowered as before, with no extra copy.

The `+=` covered is the overloaded one: `String`, `Array` (`ts_concat_assign`) and user
operators, through subscripts, members, `self`, class properties, globals and `inout`
parameters.

`t.a += t.b` on a labeled tuple of Strings is a separate typing gap (#341).
