//! Printing labeled tuples: Swift shows `(name: "Ann", score: 91)` for a value of type
//! `(name: String, score: Int)`. Rust tuples carry no labels, so the lowering passes them:
//!
//! ```ignore
//! { use ::rustyswift_rt::labeled::{LabeledSwift as _, LabeledDebug as _};
//!   (&::rustyswift_rt::labeled::Labeled(&["name", "score"], &t)).ts_labeled() }
//! ```
//!
//! Autoref specialization picks [`LabeledSwift`] when every element has a
//! [`SwiftDescription`], and the `Debug` rendering of the tuple otherwise
//! (what `print` would show without labels).

use crate::describe::SwiftDescription;
use std::fmt::Debug;

/// Element labels (`""` for an unlabeled element) and the tuple.
pub struct Labeled<'a, T: ?Sized>(pub &'a [&'a str], pub &'a T);

/// Priority 1: every element has a Swift description.
pub trait LabeledSwift {
    /// `(a: 1, b: "x")`
    fn ts_labeled(&self) -> String;
}

/// Priority 2: the `Debug` rendering, without labels.
pub trait LabeledDebug {
    /// `(1, "x")`
    fn ts_labeled(&self) -> String;
}

impl<T: Debug + ?Sized> LabeledDebug for &Labeled<'_, T> {
    fn ts_labeled(&self) -> String {
        format!("{:?}", self.1)
    }
}

fn render(labels: &[&str], items: Vec<String>) -> String {
    let parts: Vec<String> = items
        .into_iter()
        .enumerate()
        .map(|(i, s)| match labels.get(i) {
            Some(l) if !l.is_empty() => format!("{l}: {s}"),
            _ => s,
        })
        .collect();
    format!("({})", parts.join(", "))
}

macro_rules! labeled_tuple {
    ($(($($n:tt $T:ident),+))*) => {$(
        impl<$($T: SwiftDescription),+> LabeledSwift for Labeled<'_, ($($T,)+)> {
            fn ts_labeled(&self) -> String {
                render(self.0, vec![$(self.1.$n.debugDescription()),+])
            }
        }
    )*};
}
labeled_tuple!((0 A, 1 B) (0 A, 1 B, 2 C) (0 A, 1 B, 2 C, 3 D) (0 A, 1 B, 2 C, 3 D, 4 E) (0 A, 1 B, 2 C, 3 D, 4 E, 5 F));

/// An array of labeled tuples: `[(key: "a", value: 1)]`.
pub struct LabeledSeq<'a, T>(pub &'a [&'a str], pub &'a [T]);

impl<T> LabeledSwift for LabeledSeq<'_, T>
where
    for<'x> Labeled<'x, T>: LabeledSwift,
{
    fn ts_labeled(&self) -> String {
        let items: Vec<String> = self.1.iter().map(|t| Labeled(self.0, t).ts_labeled()).collect();
        format!("[{}]", items.join(", "))
    }
}

impl<T: Debug> LabeledDebug for &LabeledSeq<'_, T> {
    fn ts_labeled(&self) -> String {
        format!("{:?}", self.1)
    }
}

/// An array of arrays of labeled tuples: `[[(key: "a", value: 1)]]`.
pub struct LabeledSeqSeq<'a, T>(pub &'a [&'a str], pub &'a [Vec<T>]);

impl<T> LabeledSwift for LabeledSeqSeq<'_, T>
where
    for<'x> Labeled<'x, T>: LabeledSwift,
{
    fn ts_labeled(&self) -> String {
        let items: Vec<String> = self.1.iter().map(|xs| LabeledSeq(self.0, xs).ts_labeled()).collect();
        format!("[{}]", items.join(", "))
    }
}

impl<T: Debug> LabeledDebug for &LabeledSeqSeq<'_, T> {
    fn ts_labeled(&self) -> String {
        format!("{:?}", self.1)
    }
}

/// A dictionary whose values are arrays of labeled tuples: `["a": [(key: "x", value: 1)]]`.
pub struct LabeledMapSeq<'a, K, T>(pub &'a [&'a str], pub &'a std::collections::HashMap<K, Vec<T>>);

impl<K: SwiftDescription, T> LabeledSwift for LabeledMapSeq<'_, K, T>
where
    for<'x> Labeled<'x, T>: LabeledSwift,
{
    fn ts_labeled(&self) -> String {
        if self.1.is_empty() {
            return "[:]".into();
        }
        let items: Vec<String> = self.1.iter().map(|(k, xs)| format!("{}: {}", k.debugDescription(), LabeledSeq(self.0, xs).ts_labeled())).collect();
        format!("[{}]", items.join(", "))
    }
}

impl<K: Debug, T: Debug> LabeledDebug for &LabeledMapSeq<'_, K, T> {
    fn ts_labeled(&self) -> String {
        format!("{:?}", self.1)
    }
}

/// An optional labeled tuple: `Optional((key: "a", value: 1))`, `nil`.
pub struct LabeledOpt<'a, T>(pub &'a [&'a str], pub &'a Option<T>);

impl<T> LabeledSwift for LabeledOpt<'_, T>
where
    for<'x> Labeled<'x, T>: LabeledSwift,
{
    fn ts_labeled(&self) -> String {
        match self.1 {
            Some(t) => format!("Optional({})", Labeled(self.0, t).ts_labeled()),
            None => "nil".to_string(),
        }
    }
}

impl<T: Debug> LabeledDebug for &LabeledOpt<'_, T> {
    fn ts_labeled(&self) -> String {
        match self.1 {
            Some(t) => format!("Optional({t:?})"),
            None => "nil".to_string(),
        }
    }
}

#[cfg(test)]
// the tests call through `&`/`&&` on purpose: that borrow picks the autoref-specialized impl
#[allow(clippy::needless_borrow)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_fallback() {
        let t = (String::from("Ann"), 91i64);
        assert_eq!((&Labeled(&["name", "score"], &t)).ts_labeled(), "(name: \"Ann\", score: 91)");
        assert_eq!((&Labeled(&["", "b"], &(1i64, 2.5f64))).ts_labeled(), "(1, b: 2.5)");
        #[derive(Debug)]
        struct Opaque;
        assert_eq!((&Labeled(&["a", "b"], &(Opaque, 1))).ts_labeled(), "(Opaque, 1)");
    }

    #[test]
    fn arrays_and_optionals() {
        let v = vec![(String::from("a"), 1i64), (String::from("b"), 2)];
        assert_eq!((&LabeledSeq(&["key", "value"], &v)).ts_labeled(), "[(key: \"a\", value: 1), (key: \"b\", value: 2)]");
        assert_eq!((&LabeledOpt(&["key", "value"], &v.first().cloned())).ts_labeled(), "Optional((key: \"a\", value: 1))");
        assert_eq!((&LabeledOpt::<(i64, i64)>(&["x", "y"], &None)).ts_labeled(), "nil");
    }
}
