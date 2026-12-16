# 341: members of a labeled-tuple local have types

A local initialized from a labeled tuple literal (`var t = (a: "t", b: "u")`) records its labels in
`FnCtx::tuple_labels`, and the lowering turns `t.a` into `t.0`. The type environment used to give up
on such a member: `member_expr_type` returned `None` for any base in `tuple_labels`. So
`t.a += t.b` did not take the `String` `+=` lowering (`t.0 += &t.1`), and rustc reported E0308.

Now the member's index comes from the same labels the lowering uses, and its type is that element
of the local's tuple type. If the local's type is unknown or has a different arity, the result is
still `None`, as before.

An annotated tuple (`var t: (a: String, b: String)`) or a function's labeled result already worked.
Its type carries the labels, and `member_type` reads them there.
