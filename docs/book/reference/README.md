# Language reference

The reference describes each part of the language precisely, with its Rust meaning. Read the
[tutorial](../tutorial.md) first if you are new to RustySwift; read
[Values and ownership](ownership.md) before anything else in this part.

| chapter | contents |
|---|---|
| [Lexical structure](lexical-structure.md) | comments, identifiers, keywords, literals, operators |
| [Types](types.md) | built-in types and their Rust equivalents, optionals, function types, `some`/`any` |
| [Values and ownership](ownership.md) | moves, `Copyable`, `copy`, `consume`, `borrowing`/`consuming`/`inout`, borrows |
| [Declarations](declarations.md) | `let`/`var`, functions, structs, enums, initializers, properties, operators |
| [Expressions](expressions.md) | operators and precedence, optionals, ranges, tuples, casts |
| [Statements](statements.md) | `if`, `guard`, `switch`, loops, `defer`, `do` |
| [Patterns](patterns.md) | bindings, tuples, enum cases, optionals, literals and ranges |
| [Generics and protocols](generics-and-protocols.md) | protocols, extensions, generic functions and types, associated types |
| [Errors](errors.md) | `throws`, typed throws, `try`, `do`/`catch`, `Result` |
| [Closures](closures.md) | syntax, function types, capturing, `var` closures |
| [Concurrency](concurrency.md) | `async`/`await`, `Task`, `async let`, task groups, cancellation, actors |
| [Strings and characters](strings.md) | Unicode semantics, the `String` and `Character` API |
| [Foundation-style string APIs](foundation.md) | deprecated: `CharacterSet`, `trimmingCharacters(in:)`, `String(format:)` and the rest, with their Rust std replacements |
| [Collections](collections.md) | `Array`, `Dictionary`, `Set` |
| [Numerics](numerics.md) | integer and floating-point types, overflow, conversions |
| [Printing](printing.md) | `print`, formatting, `CustomStringConvertible` |
| [Modules, access control and packages](modules.md) | multi-file modules, `public`/`internal`/`private`, libraries, `rustyswift.toml` packages |
| [Rust interop](rust-interop.md) | Rust methods and types, derives, what is missing |
| [Diagnostics guide](diagnostics.md) | the common errors and how to fix them |
