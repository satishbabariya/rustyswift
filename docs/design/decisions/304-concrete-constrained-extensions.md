# Constrained extensions with same-type requirements (#304)

These forms now work:
- `extension Array where Element == Int`, and `extension [Int]`;
- `extension Dictionary where Key == String, Value == Int`;
- `extension Optional where Wrapped == Int`;
- `extension Sequence where Element == Int`;
- `extension Box where T == String`, and `extension Box<String>`;
- `extension Pair where First == Second`;
- `extension Container where Item == Int`, a protocol extension fixing an associated type.

**One representation.** `same_type.rs` turns the generic-argument spellings (`Box<String>`,
`[Int]`, `[K: V]`, `T?`) into the `where` form. It then puts the fixed type into the members
and into the extension's other requirements, using `file_private::substitute_in`, a `Renamer`
that can also replace a type name with a whole type (`Element` → `[Int]`). A simple name also
renames expressions such as `Element.self`.

The same-type requirements themselves stay on the extension. `same_type::ext_substitution`
reads them again in the lowering, so the pass and the lowering agree on which parameters are
fixed:
- When two parameters are made equal, the one declared later is replaced.
- A chain of requirements (`Second == First, First == Int`) is resolved in order.
- A conflicting requirement is left alone and reported as unsupported.

**Lowering.**
- *A crate type.* The conditional extension's impl keeps only the free parameters, with the
  other requirements, and its self type is the instantiation: `impl Box<String>`,
  `impl<First> Pair<First, First>`. A conformance on such an extension
  (`extension Box: Summable where T == [Int]`) is implemented for that type only.
- *A standard type.* The extension trait has one generic parameter per free implicit
  parameter, and it is implemented for the instantiation: `trait Ext {…} impl Ext for Vec<i64>`.
  - `extension Sequence where Element == Int` gets no String impl, because a String's elements
    are Characters.
  - A Dictionary's `Key` and a Set's `Element` now get Swift's implicit `Hashable` bound in every
    extension. Before, `values` was unusable in `extension Dictionary`.
- *A protocol extension.* `where Item == Int` is lowered like `where Self.Item == Int`, as
  `Self: Container<Item = i64>` on each default method.

**Overloads.** Members of `extension Array where Element == Int` and `… == String` are
separate overload scopes (`overloads.rs`), so both may declare `describe()`. Rust's method lookup
only considers the trait whose impl applies to the receiver. Calling a member on another
instantiation is rustc's "no method named `shout` found for type `Box<Int>`… the method was
found for `Box<String>`".

**Libraries.** A public type's constrained extensions are in its interface, as before. The client
runs the same pass over the interface. A standard type's extensions are still not exported.

**Not covered.** A member's own `where` on the enclosing type's parameters
(`func both() where First == Second` inside `Pair`). Rust would need a separate impl for that one
method. The same member works in a constrained extension, and the error says what is
supported.
