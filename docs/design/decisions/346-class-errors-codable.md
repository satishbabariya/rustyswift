# `Error` and `Codable` on classes, in hierarchies too (#346)

`Codable` (also `Encodable` and `Decodable`) is a marker in rustyswift: nothing is lowered for it
(see `generics-and-protocols.md`). A class without subclasses already accepted it. A class in a
hierarchy did not, and neither kind of class could be thrown. An untyped error is a
`Box<dyn std::error::Error>`, `From` boxes the thrown value, and `Rc<C>` cannot implement
`std::error::Error`: the trait and `Rc` are both foreign to the program.

**Decision.**
- **Markers.** `Codable`, `Encodable` and `Decodable` are accepted in hierarchies, as they are
  everywhere else.
- **Throwing.** The runtime has one error type for class objects:
  `ClassError(Rc<dyn ClassObject>)`. It is `Debug`, `Display` (the object's description) and
  `Error`. A `throw` of a class value wraps it: `From::from(ClassError(v as Rc<dyn ClassObject>))`
  (`class_error_value`).
- **Catching.** A `catch let e as C` or `catch is C`, with `C` a class, takes the object out with
  `ts_error_object(&*e)`. It downcasts the object with #392's `ts_downcast_object::<C>` or
  `ts_downcast_dyn_object::<dyn C__Class>`, so a subclass's object matches a superclass's
  clause, as in Swift. `error as? C`, `is` and `as!` on an `any Error` do the same. The implicit
  `error` of an untyped catch-all is now typed `any Error`, so those casts see it.
- **Typed throws.** `throws(Failure)` keeps the reference itself (`Result<_, Rc<dyn
  Failure__Class>>`). A thrown subclass value is upcast to it.
- **Printing.** `print(error)` and the top-level trap print the object's description
  (`main.Failure`, or its `description`), as Swift does.

**Still not supported:** `e as? C` where `e` is bound by a pattern on a `Result`'s failure
(`case .failure(let e)`). Such a binding has no known type, the same gap any error type has
there.

Tests: `tests/run/class_errors`; `tests/fail/inherit_protocol_errors` now uses `Sequence` as
the unsupported conformance.
