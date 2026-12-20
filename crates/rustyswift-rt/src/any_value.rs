//! Swift's `Any`: a copyable box of any value, `Box<dyn SwiftAny>`, that a dynamic cast
//! (`x as? Int`, `x as? any P`, `x is Point`) looks into through [`SwiftAny::ts_as_any`].
//!
//! The compiler boxes a value with [`ts_any`], or with [`ts_any_described`] when its type is
//! printable, so that `print(x)` of an `Any` shows the value as Swift does. A value of
//! unprintable type prints as `<value>`.
//!
//! Every function here is generic or `#[inline]`: the runtime's own code is the same as without
//! `Any`, so a program that does not use it compiles to the same machine code.

use std::any::Any;

use std::rc::Rc;

use crate::class::ClassObject;
use crate::describe::SwiftDescription;

/// The object of an `Any` box.
pub trait SwiftAny: Any {
    /// A copy of the boxed value, boxed (`Any` has value semantics).
    fn ts_clone_any(&self) -> Box<dyn SwiftAny>;
    /// The boxed value, for a downcast.
    fn ts_as_any(&self) -> &dyn Any;
    /// `description` (or `debugDescription`) of the value, when its type is printable.
    fn ts_describe(&self, debug: bool) -> Option<String>;
    /// The class object, when the value is a class reference (`x as? Animal` looks at its
    /// dynamic class, a subclass too).
    fn ts_object(&self) -> Option<Rc<dyn ClassObject>> {
        None
    }
}

/// A value of a type that need not be printable.
#[derive(Clone)]
#[doc(hidden)]
pub struct AnyPlain<T>(pub T);

/// A value of a printable type.
#[derive(Clone)]
#[doc(hidden)]
pub struct AnyDescribed<T>(pub T);

impl<T: Any + Clone> SwiftAny for AnyPlain<T> {
    fn ts_clone_any(&self) -> Box<dyn SwiftAny> {
        Box::new(self.clone())
    }
    fn ts_as_any(&self) -> &dyn Any {
        &self.0
    }
    fn ts_describe(&self, _debug: bool) -> Option<String> {
        None
    }
}

impl<T: Any + Clone + SwiftDescription> SwiftAny for AnyDescribed<T> {
    fn ts_clone_any(&self) -> Box<dyn SwiftAny> {
        Box::new(self.clone())
    }
    fn ts_as_any(&self) -> &dyn Any {
        &self.0
    }
    fn ts_describe(&self, debug: bool) -> Option<String> {
        Some(if debug { self.0.debugDescription() } else { self.0.description() })
    }
}

/// A class reference, with its object for a cast to a class.
#[derive(Clone)]
#[doc(hidden)]
pub struct AnyObjectRef<T>(pub T, pub Rc<dyn ClassObject>);

impl<T: Any + Clone> SwiftAny for AnyObjectRef<T> {
    fn ts_clone_any(&self) -> Box<dyn SwiftAny> {
        Box::new(self.clone())
    }
    fn ts_as_any(&self) -> &dyn Any {
        &self.0
    }
    fn ts_describe(&self, _debug: bool) -> Option<String> {
        Some(self.1.ts_object_description())
    }
    fn ts_object(&self) -> Option<Rc<dyn ClassObject>> {
        Some(Rc::clone(&self.1))
    }
}

/// A class reference `v` (`object` is the same reference) as an `Any`.
pub fn ts_any_object<T: Any + Clone>(v: T, object: Rc<dyn ClassObject>) -> Box<dyn SwiftAny> {
    Box::new(AnyObjectRef(v, object))
}

/// `v` as an `Any`.
pub fn ts_any<T: Any + Clone>(v: T) -> Box<dyn SwiftAny> {
    Box::new(AnyPlain(v))
}

/// `v` (of a printable type) as an `Any`.
pub fn ts_any_described<T: Any + Clone + SwiftDescription>(v: T) -> Box<dyn SwiftAny> {
    Box::new(AnyDescribed(v))
}

impl dyn SwiftAny {
    /// The boxed value, for a downcast: an inherent method of the object, so a call on an `Any`
    /// behind any number of references (`&&Box<dyn SwiftAny>`) reaches it.
    #[doc(hidden)]
    #[inline]
    pub fn __ts_dyn_any(&self) -> &dyn Any {
        self.ts_as_any()
    }
    /// The class object it holds, if it holds one (`ts_downcast_object`).
    #[doc(hidden)]
    #[inline]
    pub fn __ts_dyn_object(&self) -> Option<Rc<dyn ClassObject>> {
        self.ts_object()
    }
}

impl std::fmt::Debug for dyn SwiftAny {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.ts_describe(true).unwrap_or_else(|| "<value>".to_string()))
    }
}

impl Clone for Box<dyn SwiftAny> {
    #[inline]
    fn clone(&self) -> Self {
        (**self).ts_clone_any()
    }
}

impl SwiftDescription for Box<dyn SwiftAny> {
    #[inline]
    fn description(&self) -> String {
        (**self).ts_describe(false).unwrap_or_else(|| "<value>".to_string())
    }
    #[inline]
    fn debugDescription(&self) -> String {
        (**self).ts_describe(true).unwrap_or_else(|| "<value>".to_string())
    }
    #[inline]
    fn ts_type_name(n: &mut crate::describe::TypeName) {
        n.std("Any")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downcast_and_describe() {
        let xs: Vec<Box<dyn SwiftAny>> = vec![ts_any_described(1i64), ts_any_described(String::from("a")), ts_any(vec![1u8])];
        let ys = xs.clone();
        assert_eq!(ys[0].ts_as_any().downcast_ref::<i64>(), Some(&1));
        assert!(ys[1].ts_as_any().is::<String>());
        assert!(!ys[2].ts_as_any().is::<i64>());
        assert_eq!(ys[1].debugDescription(), "\"a\"");
        assert_eq!(ys[2].description(), "<value>");
    }
}
