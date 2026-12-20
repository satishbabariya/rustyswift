//! Swift pattern bindings are copies; Rust match ergonomics bind `&T` when matching on a
//! reference (`switch self`, `for x in xs.iter()`). The compiler rebinds each pattern
//! variable as `let x = ::rustyswift_rt::Unref::new(x).ts_unref();`, and method resolution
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

/// The owned value of a binding that a borrowed match made a reference (a match whose patterns
/// look inside an `Rc` payload): `Owned::new(x).ts_owned()` is a copy of `*x` for `x: &T`, and `x`
/// itself otherwise. Picked like [`Unref`]: [`OwnedRef`] by value first, then [`OwnedKeep`].
pub struct Owned<T>(Cell<Option<T>>);

impl<T> Owned<T> {
    pub fn new(v: T) -> Self {
        Owned(Cell::new(Some(v)))
    }
}

/// `&T` → a copy of the `T`.
pub trait OwnedRef<T> {
    fn ts_owned(self) -> T;
}
impl<T: Clone> OwnedRef<T> for Owned<&T> {
    #[inline]
    fn ts_owned(self) -> T {
        self.0.into_inner().expect("owned value").clone()
    }
}

/// Anything else: unchanged.
pub trait OwnedKeep<T> {
    fn ts_owned(&self) -> T;
}
impl<T> OwnedKeep<T> for Owned<T> {
    #[inline]
    fn ts_owned(&self) -> T {
        self.0.take().expect("owned value")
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

/// The `T` inside a `Box<T>` reached by value or through a reference (`&Box<dyn P>`, a loop over
/// a borrowed `[any P]`): `ts_box_ref::<dyn P, _>(&p)`.
pub fn ts_box_ref<T: ?Sized, B: std::borrow::Borrow<Box<T>>>(b: &B) -> &T {
    &**b.borrow()
}
