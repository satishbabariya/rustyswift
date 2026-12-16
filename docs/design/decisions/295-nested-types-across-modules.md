# A library's nested types in an importing module (#295)

A client can now name a library's nested types as Swift does: `Canvas.Pixel`,
`Graphics.Canvas.Pixel` with the module name, and `Box<Int>.Slot` for a type nested in a
generic type.

The interface is sliced from the library's source, so it already contained each nested type,
inside its enclosing declaration. The bug was that hoisting had also added the hoisted copy as a
top-level item. That copy was written to the interface a second time, under its simple name
(`public struct Pixel` at the top level). Clients then saw two `Pixel`s and two `Mode`s, which
made enum cases ambiguous.

The fix has two parts:
- Interfaces leave out hoisted types (`nested::is_hoisted`).
- The client hoists the interfaces together with its own files. `nested::hoist` now takes the
  externals and the library names, so references resolve to the same `Outer__nested__Inner`
  item the library compiled. This includes references inside the interface's own text, such as
  `var pixels: [Pixel]`.

Because of this, the interfaces are loaded before hoisting, and their `import`s are read from the
files' items.

**Access.** A client may name only the library's `public` nested types. Naming any other is an
error worded as Swift's: "'Cache' is inaccessible due to 'internal' protection level". The
interface's own text, such as an internal stored property whose type is an internal nested
type, is not checked.

**Module qualifier.** `Lib.Outer.Inner` drops `Lib` only when the rest resolves to a nested
type. That way a local variable or a type named like the library is unaffected. With two
segments (`Lib.Outer`), the existing qualifier stripping (#265) applies.

Tests: the packages `tests/modules/packages/Graphics`, `GraphicsApp` (a nested struct, an enum,
a type nested in an extension, a generic outer type, a nested type from a second file, and
`Lib.Outer.Inner`) and `BadGraphicsApp` (an internal nested type).
