# Same-type requirements between generic parameters (#296)

Two forms now work: `where T == U` (and `where T == Int`) on a function's own generic
parameters, and `where A.Element == B.Element` or `where T == S.Element` between associated
types.

**A parameter equal to another type.** Rust has no type-equality bound for type parameters.
Swift's generic signature minimization treats `T == U` as one parameter. tswift does the same
as an AST pass before indexing (`crates/tswiftc/src/same_type.rs`):
- The later parameter is removed, and the earlier one replaces it throughout the function: its
  signature, its `where` clause and its body. The rename uses `file_private::rename_in`.
- The removed parameter's bounds move to the one that replaces it.
- When the other side is not one of the function's own parameters, it replaces the own one. That
  side can be the enclosing type's parameter (`where A == First`) or a concrete type
  (`where T == Int`, which Swift warns makes `T` non-generic).
- Chains (`T == U, U == V`) collapse to the first parameter.
- Callers are unchanged. Swift infers one type for both, and so does rustc. A call with two
  different types is rustc's mismatched-types error at the second argument.
- Only a simple name can replace a parameter. With `where T == [Int]` the requirement stays and
  is reported as unsupported.
- Interfaces get the same pass, so a client indexes the signature the library compiled.

**Associated types.** #292 lowered `S.Element == X` to `S: P<Element = X>`.
- The lowering now also tries the requirement the other way round, so `T == S.Element` works.
- With an associated type on both sides, the left one is bound to the right one:
  `A: Sequence<Element = B::Element>`.
- rustc normalizes `A::Element` to `B::Element`, so values of the two element types compare and
  mix freely.

**Not covered.** Same-type requirements on a type's or an extension's parameters, such as
`extension Pair where First == Second`, `extension Box where T == String` and
`extension Array where Element == Int`. They need an impl for a specific instantiation, and the
extension lowering does not build one yet. `extension Box<String>` has the same gap: its
arguments are ignored. These are reported as "this same-type requirement is not supported yet".
