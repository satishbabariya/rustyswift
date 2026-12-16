# `Error` as a type boxes concrete errors; optional `var`s start as nil (#271)

`norm_ty` maps the bare type `Error` (when no crate type has that name) to `any Error`,
`TypeKind::Any([Error])`. Every expected-type path then boxes a concrete error the same way
it boxes into `any P`: `let e: Error? = E.a`, `errs.append(E.a)` into `[Error]`, and passing
`E.a` to an `Error` or `Error?` parameter. Before this change only `any Error`, written out,
was boxed. The bare spelling lowered to the same Rust type, but values were not converted.

`foreign_copy` no longer copies `T.member` when `T` names a type (an enum case or a static).
That value is new, not a place, and the copy landed on the boxed result
(`(Box::new(E::a) as Box<dyn Error>).clone()`).

The retry pattern in the issue (`var lastError: Error?`, assigned in a loop) also needed
Swift's implicit `nil`. A `var` with an optional type annotation and no initializer starts
as `nil`:
- **locals:** initialized to `None` in `stmt.rs`;
- **top-level variables:** the driver fills in a `nil` initializer before indexing, so a
  global cell gets one.

A `let` gets no implicit `nil`, as in Swift. Stored properties are not changed by this note.
