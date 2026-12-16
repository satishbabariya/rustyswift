# Closures in stored tuples, protocols refining Error (#207, #227)

- **Closures inside tuples (#207).** `norm_ty` now normalizes tuple elements too, so a type alias
  for a function type inside a tuple (`[(String, Rule)]`, `typealias Rule = (Int) -> Int`) is seen
  as a closure. A struct with such a field no longer derives `Debug`; it derives only `Clone`, the
  same as a struct with a closure field. A call of a tuple element that holds a closure (`r.1(x)`,
  or `r.apply(x)` on a `(name: String, apply: Rule)`) is lowered as `(r.1)(x)`. It calls the
  element in place, because Rust would read `r.1(x)` as a method call.
- **Protocols that refine `Error` (#227).** A struct or enum conforms to `Error` when any protocol
  it conforms to has `Error` among its transitive conformances (`owners_for`). Examples are
  `struct NotFound: HTTPError` with `protocol HTTPError: AppError` and `protocol AppError: Error`.
  The type then gets the `Debug`/`Display`/`std::error::Error` impls, as with a direct `: Error`.

No deviations from Swift.
