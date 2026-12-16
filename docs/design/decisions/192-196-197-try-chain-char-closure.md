# #192, #196, #197 — `try` over a throwing initializer's member chain; Character arguments; `$0` types

## #192 — `try! T(...).member`

**Decision.** A call of a type whose initializer with the call's labels throws counts as a
known throwing call. `try`/`try!`/`try?` over an expression containing one then marks that call
(`?`, `.unwrap()`, or a labeled block yielding `nil`), not the whole expression, so
`try! Name(parsing: s).text` unwraps the initializer's result and then reads `.text`, as in
Swift.

## #196 — a double-quoted literal passed to a `Character` parameter

Already handled on main (the literal takes the parameter's type for free functions, methods,
static methods, class methods, defaults and extensions). This adds a regression test only.

## #197 — closure parameter types from an Array's element type

**Decision.** The parameter-type hint for closures passed to element-wise standard-library
methods (`map`, `filter`, `sorted`, `reduce`, …) now covers every known element type, not only
classes, labeled tuples and crate types. `["q"].map { $0 + $0 }` knows `$0: String`, so `+`
lowers as string concatenation.
