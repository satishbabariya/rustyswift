# Stored properties without a type annotation (#124)

**Decision.** A stored property of a struct or class written without a type
(`var best = Int.min`, `var mode = Mode.idle`, `var stats = Stats()`,
`var memory = [Int](repeating: 0, count: 3)`) gets the type the type environment gives its
initializer. A Rust field needs a type, so this has to be settled before any item is lowered.

**Lowering.** `lower/infer.rs`, run by the driver between indexing and lowering:
1. build the index as before;
2. `Lcx::infer_stored_types` walks every struct and class (nested types and extensions
   included), and for each unannotated, non-static, single-name stored property whose
   initializer is not a plain literal (those the index already types), asks `type_of` with the
   declaring type's `Self` and generic parameters in scope and an empty static function
   context. A type with no unknown parts is written into the AST (`VarDecl::ty`), as if the
   user had annotated it;
3. if anything changed, the index is rebuilt from the annotated file, so field types are known
   to member access, memberwise initializers, `self.x` in methods and class storage alike.

`type_of` learned two constructor forms on the way: `[T](repeating: x, count: n)` and
`Array(repeating: x, count: n)` (`[T]` / `[type of x]`), and `Dictionary<K, V>(…)` with
arguments.

**Failure.** When `type_of` does not know the type (a Rust crate call, an unknown function),
the error is now "cannot infer the type of stored property `x` from its initializer", with the
note "add a type annotation: `var x: <Type> = …`". It is not inference: as everywhere in the
type environment, an unknown type is reported, never guessed.

**Deviations.** Swift infers from any expression; tswift only from what `type_of` knows. A
default value that names the type's generic parameter (`var items = [T]()`) is still
inlined at the construction site, where `T` is not in scope (a separate, older limitation).
