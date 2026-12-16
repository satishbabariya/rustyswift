# Overloading by parameter type (#266)

Functions of one scope (the top level, or a type with its extensions) may now share a base name and
labels when their parameter types differ: `describe(_: Int)` and `describe(_: String)`.

**Names.** A pre-pass (`crates/tswiftc/src/overloads.rs`) runs before indexing and renames each
function of such a set to `{base}_ts{n}`. Everything after the pre-pass sees ordinary functions
with distinct names, so the index, mangling, `throws` tracking and lowering need no changes.

**Calls.** `Lcx::resolve_overload` (`lower/overload.rs`) rewrites a call of an overloaded name into
a call of one renamed function. Lowering, `type_of` and the `try` check all use it. Each argument
scores 2 for an exact type match, 1 for a conversion, or fails:

- a literal converting to another numeric type, or a string literal to `Character`;
- a value wrapped in an optional;
- an `any` parameter;
- an argument whose type is unknown.

An implicit member (`.rule`, `.text("a")`) matches a crate type exactly when the type has that case
or static member. The highest unique total wins. No fit gives "no exact matches in call to
`f(_:)`", and a tie gives "ambiguous use of `f(_:)`", with the candidates as notes, as in Swift.
Two declarations with the same parameter types give "invalid redeclaration".

**Limits.** These sets are reported, and must differ in labels instead:

- **Generic functions:** choosing among them needs a constraint solver.
- **Functions with a default or variadic parameter:** a call's arity no longer identifies the
  parameters.
- **`public` functions:** a library's Rust names must not depend on overload resolution in the
  client.
- **Methods named like a protocol requirement:** witnesses are found by name.

A bare reference to an overloaded name (`let f = describe`) is an error, because there is no call
to choose by. Wrapping the call in a closure picks one.
