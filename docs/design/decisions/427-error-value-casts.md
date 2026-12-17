# #427: `error as? T` for concrete error types

**Decision.** On an `any Error`, `as?`, `is` and `as!` work for any concrete type that is not a
class: an enum or struct of the program, or a Rust error type such as `std.io.Error`. Before, only
`catch let e as T` and class targets worked, and `error as? std.io.Error` in a catch-all was
"dynamic casts are not supported". (Gap 2 of section 4 of
[rust-std-library.md](../proposals/rust-std-library.md).)

**Lowering** (`Lcx::error_value_cast`, `lower/class.rs`): `error as? T` is
`(&::rustyswift_rt::errors::ts_error_cast::<T>(&*error)).ts_get()`. `ts_error_cast` is
`downcast_ref` on the `dyn Error`, wrapped in `ErrorCast`; `ts_get` picks by autoref
specialization: `ErrorCastClone` (`T: Clone`, a copy: `Option<T>`) or `ErrorCastRef` (a borrow:
`Option<&T>`). `is` adds `.is_some()`, `as!` adds `.expect("Could not cast value of type 'any
Error' to 'T'")`. Protocols, `Error` itself and generic parameters are not concrete and keep the
old error.

**Deviation from Swift.** A non-`Clone` Rust error is borrowed from `error`, so the bound value
cannot outlive the `catch` (it can be read, printed, and its methods called).
