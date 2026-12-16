# Generic subscripts, class subscripts, multi-index subscripts through protocols (#235)

These close the "not covered" list of #206.

- **Multi-index subscripts through a protocol.** `Lcx::user_subscript` resolves `m[r, c]` on a
  value whose static type is a generic parameter, `some P` or `any P` through the protocol's
  subscript requirement. It uses `dispatch::static_protocols`, transitively. The indices then
  form the tuple index type of the `SubscriptGet<(I, J)>` supertrait from #206.
- **Labeled indices.** `Index::subscript_on` matches index labels, so `s[key: k]` and `s[i]` can
  coexist. It falls back to the first subscript with that many indices, which keeps the "expected
  label" diagnostic. The trait impls call the accessor by its mangled name
  (`ts_subscript_get2__key`). Before, a labeled subscript failed to compile.
- **Generic subscripts** (`subscript<K: Hashable>(_ k: K) -> Int`) get no `SubscriptGet`/`Set`
  impls. Blanket impls for two generic subscripts would overlap. Instead, the call sites call
  the accessor methods directly: `s.ts_subscript_get0(k)`, and for an assignment or compound
  assignment `s.ts_subscript_set0(k, v)`. An index whose parameter type mentions the subscript's
  own parameters is lowered without context.
- **Subscripts in a class.** The accessors take `&self`, because the fields are cells. A class's
  computed-property setter now takes `&self` too. Before, `obj.prop = v` on a class with a
  computed setter failed to borrow. The runtime traits are implemented for the storage type `C`.
  `SubscriptSet` is also implemented for `&C`. A call site whose receiver is an object reaches it
  as `Deref::deref(&obj)` (`&C`), and as `&mut Deref::deref(&obj)` for a set. So
  `let g = Grid(); g[1, 2] = 5` and `self[i, i] = v` inside a method work.

**Not covered.** A protocol cannot require a generic subscript ("a protocol cannot require a
generic subscript yet"), and a generic subscript cannot witness a requirement, which is never
generic. Two non-generic subscripts with the same index types but different labels would still
need distinct trait impls.
