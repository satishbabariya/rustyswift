//! Swift `Optional` (`Option<T>`) and `Result` (`Result<T, E>`) extras.
//! Rust's inherent `Option`/`Result` API is used as is. Only the names the
//! compiler renames (`map` → `ts_map`) and Swift-only names are added.

/// Swift `Optional` methods on `Option<T>`.
pub trait SwiftOptional {
    /// Swift `Wrapped`.
    type Wrapped;
    /// Swift `Optional.map(_:)` (the compiler renames every `map` to `ts_map`).
    fn ts_map<U, F: FnOnce(Self::Wrapped) -> U>(self, f: F) -> Option<U>;
    /// Swift `Optional.flatMap(_:)` (Rust `and_then`).
    fn flatMap<U, F: FnOnce(Self::Wrapped) -> Option<U>>(self, f: F) -> Option<U>;
}

impl<T> SwiftOptional for Option<T> {
    type Wrapped = T;
    fn ts_map<U, F: FnOnce(T) -> U>(self, f: F) -> Option<U> {
        self.map(f)
    }
    fn flatMap<U, F: FnOnce(T) -> Option<U>>(self, f: F) -> Option<U> {
        self.and_then(f)
    }
}

/// Swift `Result` methods on `Result<T, E>`. A Swift `Result` is a value: the methods read it
/// (`&self`) and work on a copy, so `r.get()` leaves `r` usable.
pub trait SwiftResult {
    /// Swift `Success`.
    type Success;
    /// Swift `Failure`.
    type Failure;
    /// Swift `Result.map(_:)` (renamed).
    fn ts_map<U, F: FnOnce(Self::Success) -> U>(&self, f: F) -> Result<U, Self::Failure>;
    /// Swift `Result.mapError(_:)`.
    fn mapError<E2, F: FnOnce(Self::Failure) -> E2>(&self, f: F) -> Result<Self::Success, E2>;
    /// Swift `Result.flatMap(_:)`.
    fn flatMap<U, F: FnOnce(Self::Success) -> Result<U, Self::Failure>>(&self, f: F) -> Result<U, Self::Failure>;
    /// Swift `Result.get()`, a throwing accessor: it returns a copy of `self`, so
    /// `try r.get()` lowers to `r.get()?`.
    fn get(&self) -> Result<Self::Success, Self::Failure>;
}

impl<T: Clone, E: Clone> SwiftResult for Result<T, E> {
    type Success = T;
    type Failure = E;
    fn ts_map<U, F: FnOnce(T) -> U>(&self, f: F) -> Result<U, E> {
        self.clone().map(f)
    }
    fn mapError<E2, F: FnOnce(E) -> E2>(&self, f: F) -> Result<T, E2> {
        self.clone().map_err(f)
    }
    fn flatMap<U, F: FnOnce(T) -> Result<U, E>>(&self, f: F) -> Result<U, E> {
        self.clone().and_then(f)
    }
    fn get(&self) -> Result<T, E> {
        self.clone()
    }
}
