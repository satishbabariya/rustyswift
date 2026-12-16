//! `indirect` enum payloads are stored as `Box<T>`; a Swift pattern binding of such a
//! payload is a `T`. The binding rebind (`::tswift_rt::Unref::new(x).ts_unref()`, see
//! [`crate::unref`]) also resolves to these by-value impls of [`UnrefCopy`], which take
//! precedence over the by-reference [`crate::UnrefKeep`]:
//! - `Box<T>` (matched by value) → `*x`;
//! - `&Box<T>` / `&mut Box<T>` (matched through a reference) → a copy of the payload.
//!
//! They extend `UnrefCopy` rather than adding a trait, so a binding whose type is not
//! inferred yet still sees a single by-value candidate.

use crate::unref::{Unref, UnrefCopy, UnrefKeep};

impl<T> UnrefCopy<T> for Unref<Box<T>> {
    #[inline]
    fn ts_unref(self) -> T {
        *UnrefKeep::ts_unref(&self)
    }
}
impl<T: Clone> UnrefCopy<T> for Unref<&mut Box<T>> {
    #[inline]
    fn ts_unref(self) -> T {
        (**UnrefKeep::ts_unref(&self)).clone()
    }
}
impl<T: Clone> UnrefCopy<T> for Unref<&Box<T>> {
    #[inline]
    fn ts_unref(self) -> T {
        (**UnrefKeep::ts_unref(&self)).clone()
    }
}

#[cfg(test)]
mod tests {
    use crate::unref::{Unref, UnrefCopy as _, UnrefKeep as _};

    #[test]
    fn unboxes_payloads() {
        let a: i64 = Unref::new(Box::new(3i64)).ts_unref();
        assert_eq!(a, 3);
        let b = Box::new(String::from("s"));
        let c: String = Unref::new(&b).ts_unref();
        assert_eq!(c, "s");
        let d: i64 = Unref::new(&5i64).ts_unref();
        assert_eq!(d, 5);
        let s = String::from("k");
        let e: &String = Unref::new(&s).ts_unref();
        assert_eq!(e, "k");
    }
}
