# #139 — nested patterns inside `indirect` payloads

**Decision.** A sub-pattern of an `indirect` case's payload that looks inside the value
(`.neg(.neg(let x))`, `.add(.num(0), let x)`) matches through the payload's `Box` with a deref
pattern. Plain name bindings and `_` keep matching the `Box` itself (a name is rebound to the
payload by `Unref`, as before).

**Lowering.** `Expr::neg(deref!(Expr::neg(inner)))`; the generated crate enables
`#![feature(deref_patterns)]` (tswiftc drives a nightly rustc; `box` patterns are gone from
it) and allows `incomplete_features`.

**Deviations.** None in behaviour. The crate now depends on an unstable rustc feature.
