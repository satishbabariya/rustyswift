# Mutation through `?` and `!` (#135)

**Decision.** An assignment target or a mutating call may go through optional chaining or a
force unwrap, as in Swift: `d[k]?[0].x *= 10`, `d[k]?.removeFirst()`, `x? += 1`, `x! += 10`,
`p!.best!.hours *= 7`.

**Lowering.**
- **Dictionary entry in a mutable chain.** `d[k]?` in a chain that assigns or calls a mutating
  method is `match d.get_mut(&k) { Some(v) => v, None => break 'oc None }` (the dictionary's
  trapping `ts_at_mut` was a `V`, not an optional). A missing key skips the whole statement, as
  in Swift.
- **`a?` as a place** is `(*match …)`: the chain's match yields a reference to the payload, so
  `counter? += 1` assigns through it and `a?[0]`/`a?.f` project from it.
- **Steps of a chain have their unwrapped type while the chain is lowered.** `type_of` makes
  every step of `a?.b.c` optional, which hid the struct behind `a?[0]` from field access (`.hours`
  became a getter call). While a chain is being lowered (`Lcx::chain_tops`), its own steps are
  typed without the chain rule, and those lookups bypass the `type_of` cache.
- **`x!` is place-like** when `x` is (`is_place_like`), so `p!.best!.hours` is the place
  `(*(*p.as_mut().unwrap()).best.as_mut().unwrap()).hours` (#108's `as_mut`/`as_ref` rule) and
  reading it borrows instead of moving the optional out.

**Deviations.** None known.
