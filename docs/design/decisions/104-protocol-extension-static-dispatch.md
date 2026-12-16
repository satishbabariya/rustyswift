# Extension-only protocol members are statically dispatched (#104)

**Decision.** A method or computed property declared only in a protocol extension (not a
requirement of the protocol) is dispatched statically, as in Swift. A conforming type's member of
the same name does not implement the protocol; it is an unrelated member that shadows the
extension's on the concrete type.

**Lowering.** The extension member stays a default method of the protocol's trait. The index
records it in `ProtocolInfo::ext_only`; `ProtocolInfo::is_witness(key)` is true only for
requirements, and every place that routes a type's (or extension's) members into
`impl P for T` asks it. So `struct Pirate: Greeter { func farewell() … }` keeps `farewell` in
the inherent `impl Pirate`:
- `Pirate().farewell()` → the inherent method (Rust prefers inherent methods);
- `g.farewell()` on `any Greeter` (`Box<dyn Greeter>`) or on a `G: Greeter` → the trait's
  default, the extension's body.

A requirement with a default in the extension is unchanged (dynamic: the type's version goes
into the impl).

**Deviations.** None known. A foreign-type extension's member named like an extension-only
method goes into the generated extension trait, as any other non-conforming member.
