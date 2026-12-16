# #206 — subscript requirements in protocols

**Decision.** A concrete type's subscript already lowers to inherent accessors plus
`impl ::tswift_rt::SubscriptGet<I>` (and `SubscriptSet<I, R>`), and `x[i]` calls those traits.
A protocol requirement `subscript(i: I) -> R { get }` therefore becomes a **supertrait** of the
protocol's trait: `trait P: SubscriptGet<I, Value = R>`. `{ get set }` adds
`SubscriptSet<I, R>`. An associated type in `R` is written `Self::Element`, which rustc accepts
in a supertrait binding. So `c[i]` with `C: P` resolves through the bound, and every
conformer's own subscript impl satisfies it. No forwarding methods are needed.

- The parser records `{ get set }` on a subscript requirement (`SubscriptDecl::settable_requirement`).
- Associated-type inference also matches a conformer's subscript against the requirement.
- `any P` (`Box<dyn P>`) gets forwarding `SubscriptGet`/`SubscriptSet` impls, so
  `items[0][i]` works on existentials.

**Not covered** (since resolved by #235). These were existing limits on subscripts in general:
- generic subscripts;
- subscripts declared in classes;
- multi-index call syntax `t[a, b]`. A tuple index works.
