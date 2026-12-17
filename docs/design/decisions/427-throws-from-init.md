# #427: `try` converts a std error with the error type's `init(_:)`

**Decision.** In a `throws(AppError)` function, `try` on a call that fails with another error type
(a std `Result<T, std.io.Error>`, or a function that `throws(OtherError)`) converts the error
with an unlabeled initializer of `AppError` that takes it: `init(_ e: std.io.Error)`. Swift has no
such conversion (a typed-throws function must convert explicitly in a `catch`); an initializer is
the Swift way to say "make an `AppError` from this", so it is the hook, rather than a protocol
conformance spelled in Rust terms (`From`).

**Lowering** (`Lcx::error_from_inits`, `lower/item.rs`). For a non-generic struct or enum that
conforms to `Error`, each initializer that has one unlabeled, owned parameter, is not failable,
throwing, async or generic, and does not take the type itself, gets

```rust
type __ts_from_AppError_1 = std::io::Error;
impl ::std::convert::From<__ts_from_AppError_1> for AppError {
    fn from(e: __ts_from_AppError_1) -> Self { Self::init(e) }
}
```

(the alias carries the lowered parameter type into the parsed glue impl). `try` is Rust's `?`,
which calls `From::from`. Two initializers whose parameters lower to the same Rust type produce
one impl. Without an initializer the error is rustc's "`?` couldn't convert the error".

**Limits.** Enums and structs derive `Clone`, so they cannot store a non-`Clone` std error such as
`std.io.Error`; the book stores `e.kind()` or `e.to_string()`. Classes and generic error types get
no conversion.
