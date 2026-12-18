//! The storage of a `lazy var` property: empty until the property is first read, then the
//! value its initializer computed. Reading takes `&self` (a `OnceCell`), so a struct's lazy
//! property can be read through a `let` binding too (Swift requires a `var`; RustySwift is
//! more permissive here).

use std::cell::OnceCell;

#[derive(Clone, PartialEq, Eq)]
pub struct LazyVar<T>(OnceCell<T>);

impl<T> LazyVar<T> {
    /// Not computed yet (the property's initial state).
    pub fn ts_new() -> Self {
        LazyVar(OnceCell::new())
    }
    /// Already set (an assignment to the property).
    pub fn ts_with(v: T) -> Self {
        LazyVar(OnceCell::from(v))
    }
    /// The value, computed by `init` on the first read.
    pub fn ts_lazy_get(&self, init: impl FnOnce() -> T) -> T
    where
        T: Clone,
    {
        self.0.get_or_init(init).clone()
    }
}

impl<T> Default for LazyVar<T> {
    fn default() -> Self {
        Self::ts_new()
    }
}

impl<T: std::hash::Hash> std::hash::Hash for LazyVar<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.get().hash(state)
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for LazyVar<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.get().fmt(f)
    }
}

/// Printed as Swift prints the storage: `nil` before the first read, then `Optional(value)`.
impl<T: crate::SwiftDescription> crate::SwiftDescription for LazyVar<T> {
    fn description(&self) -> String {
        match self.0.get() {
            Some(x) => format!("Optional({})", x.debugDescription()),
            None => "nil".into(),
        }
    }
    fn debugDescription(&self) -> String {
        self.description()
    }
    fn ts_type_name(n: &mut crate::describe::TypeName) {
        n.std("Optional");
        n.arg::<T>();
    }
}

#[cfg(test)]
mod tests {
    use super::LazyVar;

    #[test]
    fn computes_once() {
        let v: LazyVar<i64> = LazyVar::ts_new();
        let mut calls = 0;
        assert_eq!(v.ts_lazy_get(|| {
            calls += 1;
            7
        }), 7);
        assert_eq!(v.ts_lazy_get(|| 9), 7);
        assert_eq!(calls, 1);
        assert_eq!(LazyVar::ts_with(3).ts_lazy_get(|| 9), 3);
    }
}
