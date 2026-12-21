# Generic and `async` requirements of class-constrained protocols

A class-constrained protocol (`protocol Store: AnyObject`) with a generic requirement
(`func put<T>(_ x: T) -> String`) was an error: its `any P`, `Rc<dyn P>`, needs a dyn-compatible
trait, which a generic method is not.

## Decision

- The protocol is lowered as any protocol: its trait has the generic method, and
  `impl<__T: ?Sized + P> P for Rc<__T>` forwards it, so `T: P` gets the method with its type
  parameters.
- `any P` is the companion of `assoc-existentials.md` (`Rc<dyn __TsDyn_P>`), which already
  covers class protocols and generic requirements (a type parameter erased to `Any`).
  `compute_pat_existentials` writes it for every such protocol of the module
  (`PatExist::class_generic`), whether or not the program names `any P`, so another module's
  protocol has it too.
- A class of a hierarchy: `P` is no supertrait of `X__Class` (`static_protocol`), and `impl P for
  dyn X__Class` forwards each requirement to its slot. The companion is a supertrait instead
  (`Lcx::companion_supertrait`), so `Rc<dyn X__Class>` converts to `any P`; the reference's impl
  of `X__Class` (`hier_rc_blanket`) requires it of the reference.
- Opening such an `any P` for a generic parameter checks the companion's uncallable members, as
  for a protocol that is not class-constrained, instead of trapping at run time.
- A class protocol with an `async` requirement gets the companion the same way when a class of a
  hierarchy of the module adopts it, or when it is public: `Rc<dyn B__Class>` did not convert
  to `any P` before (a Rust error).
- Requirements with `Self` (`class-protocol-self.md`): generic, `async` and settable ones too.

## Related fixes

- A computed property renamed for Rust (`count` is `ts_count`) now meets a protocol requirement in
  a class hierarchy (`hier_protocol_impls` compared the lowered name with the requirement's).
- `A.self` of a class with subclasses binds `T` of a `T.Type` parameter in the type environment
  (`class_metatype_arg`), so `gen(x, A.self)?.name` is the class's property, not a field of
  another class with a stored property of that name.
- `a.link = x` on a `let` of a class whose property meets a class protocol's `{ get set }`
  requirement uses the object's `&self` setter (`class_protocol_receiver`), not the protocol's
  `&mut self` one.

## Deviations

- A generic requirement called on `any P` gets `Any` for its type parameters, and one whose type
  parameter has another constraint, or whose result is a type parameter, cannot be called on it
  (as for other protocols).
