//! Swift pattern bindings are copies; Rust match ergonomics bind `&T` when matching on a
//! reference (`switch self`, `for x in xs.iter()`). The compiler rebinds each pattern
//! variable as `let x = ::tswift_rt::Unref::new(x).ts_unref();`, and method resolution
//! (autoref specialization) picks:
//! - [`UnrefCopy`] (by-value receiver) when `x: &T` with `T: Copy` → `*x`;
//! - [`UnrefKeep`] (by-reference receiver, probed later) otherwise → `x` unchanged.

use std::cell::Cell;

/// Wrapper used by the binding lowering; see the module docs.
pub struct Unref<T>(Cell<Option<T>>);

impl<T> Unref<T> {
    pub fn new(v: T) -> Self {
        Unref(Cell::new(Some(v)))
    }
}

/// `&T` where `T: Copy` → `T`.
pub trait UnrefCopy<T> {
    fn ts_unref(self) -> T;
}
impl<T: Copy> UnrefCopy<T> for Unref<&T> {
    #[inline]
    fn ts_unref(self) -> T {
        *self.0.into_inner().expect("unref value")
    }
}
impl<T: Copy> UnrefCopy<T> for Unref<&mut T> {
    #[inline]
    fn ts_unref(self) -> T {
        *self.0.into_inner().expect("unref value")
    }
}

/// Anything else: unchanged.
pub trait UnrefKeep<T> {
    fn ts_unref(&self) -> T;
}
impl<T> UnrefKeep<T> for Unref<T> {
    #[inline]
    fn ts_unref(&self) -> T {
        self.0.take().expect("unref value")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_refs_to_copy_types_and_keeps_others() {
        let x = 5i64;
        let a: i64 = Unref::new(&x).ts_unref();
        assert_eq!(a, 5);
        let b: i64 = Unref::new(6i64).ts_unref();
        assert_eq!(b, 6);
        let s = String::from("s");
        let c: &String = Unref::new(&s).ts_unref();
        assert_eq!(c, "s");
        let o = String::from("o");
        let d: String = Unref::new(o).ts_unref();
        assert_eq!(d, "o");
    }
}
