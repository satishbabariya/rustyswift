//! Swift's implicit promotion of `T` to `T?`.
//!
//! The compiler has no type information, so for a value flowing into an Optional slot
//! (`return x` in a function returning `Int?`, `let y: Int? = x`, an `Int?` argument) it
//! emits `::rustyswift_rt::Promote::new(x).ts_promote()`. Method resolution (autoref
//! specialization) then picks:
//! - [`PromoteOptional`] (by-value receiver) when `x: Option<T>` → returned unchanged;
//! - [`PromoteValue`] (by-reference receiver, probed later) otherwise → `Some(x)`.

use std::cell::Cell;

/// Wrapper used by the promotion lowering; see the module docs.
pub struct Promote<T>(Cell<Option<T>>);

impl<T> Promote<T> {
    pub fn new(v: T) -> Self {
        Promote(Cell::new(Some(v)))
    }
}

/// Already optional: pass through.
pub trait PromoteOptional<T> {
    fn ts_promote(self) -> Option<T>;
}
impl<T> PromoteOptional<T> for Promote<Option<T>> {
    #[inline]
    fn ts_promote(self) -> Option<T> {
        self.0.into_inner().flatten()
    }
}

/// Plain value: wrap in `Some`.
pub trait PromoteValue<T> {
    fn ts_promote(&self) -> Option<T>;
}
impl<T> PromoteValue<T> for Promote<T> {
    #[inline]
    fn ts_promote(&self) -> Option<T> {
        self.0.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promotes_values_and_passes_options() {
        let a: Option<i64> = Promote::new(5i64).ts_promote();
        assert_eq!(a, Some(5));
        let b: Option<i64> = Promote::new(Some(7i64)).ts_promote();
        assert_eq!(b, Some(7));
        let c: Option<i64> = Promote::new(None::<i64>).ts_promote();
        assert_eq!(c, None);
        let s: Option<String> = Promote::new(String::from("x")).ts_promote();
        assert_eq!(s.as_deref(), Some("x"));
    }
}
