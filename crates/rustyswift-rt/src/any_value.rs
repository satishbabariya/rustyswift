//! Swift's `Any`: a copyable box of any value, `Box<dyn SwiftAny>`, that a dynamic cast
//! (`x as? Int`, `x as? any P`, `x is Point`) looks into through [`SwiftAny::ts_as_any`].
//!
//! The compiler boxes a value with [`ts_any`], or one of its variants when it knows more about
//! the value's type: [`ts_any_described`] when the type is printable (so `print(x)` of an `Any`
//! shows the value as Swift does; otherwise it prints as `<value>`), [`ts_any_conforming`] when
//! the type lists its protocol conformances ([`SwiftConforms`]), [`ts_any_object`] for a class
//! reference (a cast to a class sees its dynamic class).
//!
//! [`SwiftConforms`] is how a value answers `x as? any P` and `x is P` for a type the
//! compiler's per-protocol table cannot name: a generic type (`Box<T>: P`) or a type of another
//! module. Each struct and enum implements it (generated), and an existential's protocol hands
//! it on (`__ts_conforms`).
//!
//! Every function here is generic or `#[inline]`: the runtime's own code is the same as without
//! `Any`, so a program that does not use it compiles to the same machine code.

use std::any::Any;

use std::rc::Rc;

use crate::class::ClassObject;
use crate::describe::SwiftDescription;

/// The protocols a type conforms to, for a dynamic cast. `proto` is the protocol's name; the
/// result is `Some` when the value conforms: the value boxed as the protocol's existential
/// (`Box<dyn P>`, in a `Box<dyn Any>`), or `()` for a protocol with no existential
/// (associated types, `Equatable`).
pub trait SwiftConforms {
    fn ts_conforms(&self, proto: &str) -> Option<Box<dyn Any>>;
}

/// What a conformance answer holds, as `T` (`Box<dyn P>`).
#[inline]
pub fn ts_conformance<T: 'static>(c: Option<Box<dyn Any>>) -> Option<T> {
    c.and_then(|b| b.downcast::<T>().ok()).map(|b| *b)
}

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
    fn ts_object(&self) -> Option<Rc<dyn ClassObject>>;
    /// The value's conformance to the protocol named `proto` ([`SwiftConforms`]), when its
    /// type said.
    fn ts_conforms(&self, proto: &str) -> Option<Box<dyn Any>>;
    /// Keep `object` as the value's class object.
    fn ts_set_object(&mut self, object: Rc<dyn ClassObject>);
    /// The Rust name of the boxed value's type (`type(of: x)`).
    fn ts_type_name(&self) -> &'static str;
}

/// A boxed value, and what the compiler knew about its type.
#[doc(hidden)]
pub struct AnyValue<T> {
    value: T,
    describe: Option<fn(&T, bool) -> String>,
    conforms: Option<fn(&T, &str) -> Option<Box<dyn Any>>>,
    object: Option<Rc<dyn ClassObject>>,
}

impl<T: Clone> Clone for AnyValue<T> {
    fn clone(&self) -> Self {
        AnyValue { value: self.value.clone(), describe: self.describe, conforms: self.conforms, object: self.object.clone() }
    }
}

impl<T: Any + Clone> SwiftAny for AnyValue<T> {
    fn ts_clone_any(&self) -> Box<dyn SwiftAny> {
        Box::new(self.clone())
    }
    fn ts_as_any(&self) -> &dyn Any {
        &self.value
    }
    fn ts_describe(&self, debug: bool) -> Option<String> {
        if let Some(d) = self.describe {
            return Some(d(&self.value, debug));
        }
        self.object.as_ref().map(|o| o.ts_object_description())
    }
    fn ts_object(&self) -> Option<Rc<dyn ClassObject>> {
        self.object.clone()
    }
    fn ts_type_name(&self) -> &'static str {
        // (a class reference: its dynamic class's name, `main.Lion`)
        match &self.object {
            Some(o) => o.ts_class_name(),
            None => std::any::type_name::<T>(),
        }
    }
    fn ts_conforms(&self, proto: &str) -> Option<Box<dyn Any>> {
        self.conforms.and_then(|c| c(&self.value, proto))
    }
    fn ts_set_object(&mut self, object: Rc<dyn ClassObject>) {
        self.object = Some(object);
    }
}

fn describe<T: SwiftDescription>(v: &T, debug: bool) -> String {
    if debug { v.debugDescription() } else { v.description() }
}

fn any_value<T: Any + Clone>(value: T) -> AnyValue<T> {
    AnyValue { value, describe: <T as TsDescriber>::ts_describer(), conforms: None, object: None }
}

/// How a value of type `T` is described, when `T` is printable: so an `Any` made from a value
/// of a generic type (`func f<T>(_ x: T) -> Any { x }`) prints it, as Swift does.
#[doc(hidden)]
pub trait TsDescriber {
    fn ts_describer() -> Option<fn(&Self, bool) -> String>;
}

impl<T> TsDescriber for T {
    #[inline]
    default fn ts_describer() -> Option<fn(&T, bool) -> String> {
        None
    }
}

impl<T: SwiftDescription> TsDescriber for T {
    #[inline]
    fn ts_describer() -> Option<fn(&T, bool) -> String> {
        Some(describe::<T>)
    }
}

/// `v` as an `Any`.
pub fn ts_any<T: Any + Clone>(v: T) -> Box<dyn SwiftAny> {
    Box::new(any_value(v))
}

/// `v` (of a printable type) as an `Any`.
pub fn ts_any_described<T: Any + Clone + SwiftDescription>(v: T) -> Box<dyn SwiftAny> {
    Box::new(AnyValue { describe: Some(describe::<T>), ..any_value(v) })
}

/// `v` (of a type that lists its conformances) as an `Any`.
pub fn ts_any_conforming<T: Any + Clone + SwiftConforms>(v: T) -> Box<dyn SwiftAny> {
    Box::new(AnyValue { conforms: Some(<T as SwiftConforms>::ts_conforms), ..any_value(v) })
}

/// `v` (of a printable type that lists its conformances) as an `Any`.
pub fn ts_any_conforming_described<T: Any + Clone + SwiftConforms + SwiftDescription>(v: T) -> Box<dyn SwiftAny> {
    Box::new(AnyValue { describe: Some(describe::<T>), conforms: Some(<T as SwiftConforms>::ts_conforms), ..any_value(v) })
}

/// `v` as an `Any`, with how it answers conformance questions (an existential's value: through
/// its protocol, `__ts_conforms`).
pub fn ts_any_with_conforms<T: Any + Clone>(v: T, conforms: fn(&T, &str) -> Option<Box<dyn Any>>) -> Box<dyn SwiftAny> {
    Box::new(AnyValue { conforms: Some(conforms), ..any_value(v) })
}

/// `v` (of a printable type) as an `Any`, with how it answers conformance questions (a
/// standard type: the standard protocols it conforms to).
pub fn ts_any_described_with_conforms<T: Any + Clone + SwiftDescription>(v: T, conforms: fn(&T, &str) -> Option<Box<dyn Any>>) -> Box<dyn SwiftAny> {
    Box::new(AnyValue { describe: Some(describe::<T>), conforms: Some(conforms), ..any_value(v) })
}

/// A class reference `v` (`object` is the same reference) as an `Any`.
pub fn ts_any_object<T: Any + Clone>(v: T, object: Rc<dyn ClassObject>) -> Box<dyn SwiftAny> {
    Box::new(AnyValue { object: Some(object), describe: None, ..any_value(v) })
}

/// `a`, keeping `object` as its class object when there is one (an `Any` made from an
/// existential that holds a class reference).
#[inline]
pub fn ts_any_set_object(mut a: Box<dyn SwiftAny>, object: Option<Rc<dyn ClassObject>>) -> Box<dyn SwiftAny> {
    if let Some(o) = object {
        a.ts_set_object(o);
    }
    a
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
    /// Its value's conformance to `proto` ([`SwiftConforms`]).
    #[doc(hidden)]
    #[inline]
    pub fn __ts_dyn_conforms(&self, proto: &str) -> Option<Box<dyn Any>> {
        self.ts_conforms(proto)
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

/// `Any` as a `CustomStringConvertible` type parameter (a generic requirement called on an
/// `any P` with `Any` for its type parameter).
impl std::fmt::Display for Box<dyn SwiftAny> {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&SwiftDescription::description(self))
    }
}

/// A value of a type the caller may not know is printable, to box as an `Any`
/// (`(&&AnyBoxer(v, conforms)).ts_any_box()`): described when its type is printable. The choice
/// is made where the type is concrete (a conformance's erasure of an associated type,
/// `assoc_exist.rs`).
pub struct AnyBoxer<T>(pub T, pub Option<fn(&T, &str) -> Option<Box<dyn Any>>>);

/// `AnyBoxer` of a printable value: the first probe step.
pub trait AnyBoxDescribed {
    fn ts_any_box(&self) -> Box<dyn SwiftAny>;
}

impl<T: Any + Clone + SwiftDescription> AnyBoxDescribed for &AnyBoxer<T> {
    fn ts_any_box(&self) -> Box<dyn SwiftAny> {
        Box::new(AnyValue { describe: Some(describe::<T>), conforms: self.1, ..any_value(self.0.clone()) })
    }
}

/// `AnyBoxer` of any other value.
pub trait AnyBoxPlain {
    fn ts_any_box(&self) -> Box<dyn SwiftAny>;
}

impl<T: Any + Clone> AnyBoxPlain for AnyBoxer<T> {
    fn ts_any_box(&self) -> Box<dyn SwiftAny> {
        Box::new(AnyValue { conforms: self.1, ..any_value(self.0.clone()) })
    }
}

/// Swift's `any Hashable`, `any Equatable`, `any Comparable` (and their compositions): an `Any`
/// that also compares, hashes and orders as its value does. Two values of different types are
/// unequal and unordered. It is also the erasure of an associated type with such a bound in an
/// existential (`assoc_exist.rs`). Built as `SwiftAnyEq::ts_new(any).ts_eq(&v).ts_hash(&v)`.
pub struct SwiftAnyEq {
    value: Box<dyn SwiftAny>,
    eq: Option<fn(&dyn Any, &dyn Any) -> bool>,
    hash: Option<fn(&dyn Any) -> u64>,
    cmp: Option<fn(&dyn Any, &dyn Any) -> Option<std::cmp::Ordering>>,
}

impl SwiftAnyEq {
    /// `value` (an `Any` of the value), comparing as nothing yet.
    #[inline]
    pub fn ts_new(value: Box<dyn SwiftAny>) -> Self {
        SwiftAnyEq { value, eq: None, hash: None, cmp: None }
    }
    /// Compares as `T` (the value's type) does.
    #[inline]
    pub fn ts_eq<T: PartialEq + 'static>(mut self, _: &T) -> Self {
        self.eq = Some(|a, b| matches!((a.downcast_ref::<T>(), b.downcast_ref::<T>()), (Some(a), Some(b)) if a == b));
        self
    }
    /// Hashes as `T` does.
    #[inline]
    pub fn ts_hash<T: std::hash::Hash + 'static>(mut self, _: &T) -> Self {
        self.hash = Some(|a| {
            use std::hash::Hasher;
            let mut h = std::collections::hash_map::DefaultHasher::new();
            if let Some(a) = a.downcast_ref::<T>() {
                a.hash(&mut h);
            }
            h.finish()
        });
        self
    }
    /// Orders as `T` does.
    #[inline]
    pub fn ts_cmp<T: PartialOrd + 'static>(mut self, _: &T) -> Self {
        self.cmp = Some(|a, b| match (a.downcast_ref::<T>(), b.downcast_ref::<T>()) {
            (Some(a), Some(b)) => a.partial_cmp(b),
            _ => None,
        });
        self
    }
    /// The value, as an `Any`.
    #[inline]
    pub fn ts_any_value(&self) -> Box<dyn SwiftAny> {
        self.value.clone()
    }
    /// The value, for a downcast.
    #[doc(hidden)]
    #[inline]
    pub fn __ts_dyn_any(&self) -> &dyn Any {
        self.value.ts_as_any()
    }
    /// Its value's conformance to `proto` ([`SwiftConforms`]).
    #[doc(hidden)]
    #[inline]
    pub fn __ts_dyn_conforms(&self, proto: &str) -> Option<Box<dyn Any>> {
        self.value.ts_conforms(proto)
    }
}

impl Clone for SwiftAnyEq {
    #[inline]
    fn clone(&self) -> Self {
        SwiftAnyEq { value: self.value.clone(), eq: self.eq, hash: self.hash, cmp: self.cmp }
    }
}

impl PartialEq for SwiftAnyEq {
    #[inline]
    fn eq(&self, o: &Self) -> bool {
        match (self.eq, self.cmp) {
            (Some(f), _) => f(self.value.ts_as_any(), o.value.ts_as_any()),
            (None, Some(c)) => c(self.value.ts_as_any(), o.value.ts_as_any()) == Some(std::cmp::Ordering::Equal),
            _ => false,
        }
    }
}

impl Eq for SwiftAnyEq {}

impl std::hash::Hash for SwiftAnyEq {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        if let Some(f) = self.hash {
            h.write_u64(f(self.value.ts_as_any()));
        }
    }
}

impl PartialOrd for SwiftAnyEq {
    #[inline]
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        self.cmp.and_then(|c| c(self.value.ts_as_any(), o.value.ts_as_any()))
    }
}

impl SwiftDescription for SwiftAnyEq {
    #[inline]
    fn description(&self) -> String {
        self.value.description()
    }
    #[inline]
    fn debugDescription(&self) -> String {
        self.value.debugDescription()
    }
    #[inline]
    fn ts_type_name(n: &mut crate::describe::TypeName) {
        n.std("AnyHashable")
    }
}

impl std::fmt::Display for SwiftAnyEq {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.value.description())
    }
}

impl std::fmt::Debug for SwiftAnyEq {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.value.debugDescription())
    }
}

#[cfg(test)]
// the tests call through `&`/`&&` on purpose: that borrow picks the autoref-specialized impl
#[allow(clippy::needless_borrow)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct Kid;
    impl SwiftConforms for Kid {
        fn ts_conforms(&self, proto: &str) -> Option<Box<dyn Any>> {
            (proto == "Named").then(|| Box::new(String::from("kid")) as Box<dyn Any>)
        }
    }

    #[test]
    fn downcast_and_describe() {
        let xs: Vec<Box<dyn SwiftAny>> = vec![ts_any_described(1i64), ts_any_described(String::from("a")), ts_any(vec![1u8]), ts_any_conforming(Kid)];
        let ys = xs.clone();
        assert_eq!(ys[0].ts_as_any().downcast_ref::<i64>(), Some(&1));
        assert!(ys[1].ts_as_any().is::<String>());
        assert!(!ys[2].ts_as_any().is::<i64>());
        assert_eq!(ys[1].debugDescription(), "\"a\"");
        assert_eq!(ys[2].description(), "[1]");
        assert_eq!(ts_conformance::<String>(ys[3].__ts_dyn_conforms("Named")).as_deref(), Some("kid"));
        assert!(ys[3].__ts_dyn_conforms("Aged").is_none());
        assert!(ys[0].__ts_dyn_conforms("Named").is_none());
        let d = (&&AnyBoxer(3i64, None)).ts_any_box();
        let p = (&&AnyBoxer(Kid, None)).ts_any_box();
        assert_eq!(d.description(), "3");
        assert_eq!(p.description(), "<value>");
        let a = SwiftAnyEq::ts_new(ts_any_described(2i64)).ts_eq(&2i64).ts_hash(&2i64).ts_cmp(&2i64);
        let b = SwiftAnyEq::ts_new(ts_any_described(3i64)).ts_eq(&3i64).ts_hash(&3i64).ts_cmp(&3i64);
        let c = SwiftAnyEq::ts_new(ts_any_described(String::from("x"))).ts_eq(&String::new());
        assert!(a == a.clone() && a != b && a != c && a < b);
        assert_eq!(a.description(), "2");
        assert_eq!(a.partial_cmp(&c), None);
    }
}

