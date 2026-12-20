//! Swift key paths as values: `KeyPath<Root, Value>`, `WritableKeyPath<Root, Value>` and
//! `ReferenceWritableKeyPath<Root, Value>` (docs/design/decisions/key-paths.md).
//!
//! The three Swift types are one Rust type, [`KeyPath`]: Swift's `WritableKeyPath` is a subclass
//! of `KeyPath`, so a writable path is usable wherever a read-only one is expected, which one
//! Rust type gives without conversions. What a path can do is decided when it is made: it holds
//! a getter, and a setter when it is writable. The compiler checks writes against the Swift
//! type it knows (`cannot assign through subscript: 'kp' is a read-only key path`); the runtime
//! check behind it only catches what that static check cannot see.
//!
//! A getter returns a copy of the value (Swift's semantics for a value type; for a class, the
//! reference). A write replaces the value through the setter: a change below the value
//! (`p[keyPath: kp].append(x)`, `p[keyPath: kp] += 1`) is a get, a change of the copy and a set,
//! as for a computed property with a setter.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

type Getter<R, V> = Rc<dyn Fn(&R) -> V>;
type Setter<R, V> = Rc<dyn Fn(&mut R, V)>;
type RefSetter<R, V> = Rc<dyn Fn(&R, V)>;

/// A key path from a `R` to a `V` (Swift's `KeyPath`, `WritableKeyPath` and
/// `ReferenceWritableKeyPath`, told apart by [`KeyPath::kind`]).
pub struct KeyPath<R, V> {
    get: Getter<R, V>,
    /// a writable path: through a mutable root (a reference-writable path has it too)
    set: Option<Setter<R, V>>,
    /// a reference-writable path: through a class reference on the way, so the root itself is
    /// not changed
    set_ref: Option<RefSetter<R, V>>,
    /// the root type as Swift spells it without sugar (`Array<Int>`)
    root: Rc<str>,
    /// the components after the root (`.address?.city`), with the arguments of subscripts:
    /// two paths are equal when they have the same root and components
    path: Rc<str>,
    /// an optional chain is part of the path: its description ends with `?`
    chained: bool,
}

/// What a key path can do: Swift's class of the key path.
// (no non-generic code in this module: the runtime's own machine code stays as it was)
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeyPathKind {
    ReadOnly,
    Writable,
    ReferenceWritable,
}

impl<R, V> Clone for KeyPath<R, V> {
    fn clone(&self) -> Self {
        KeyPath {
            get: Rc::clone(&self.get),
            set: self.set.clone(),
            set_ref: self.set_ref.clone(),
            root: Rc::clone(&self.root),
            path: Rc::clone(&self.path),
            chained: self.chained,
        }
    }
}

impl<R: 'static, V: 'static> KeyPath<R, V> {
    /// A read-only key path (`KeyPath`). `args` are the arguments of the subscripts in the path,
    /// evaluated when it was made; the closures get them back.
    pub fn ts_read_only<A: 'static>(root: &str, path: String, chained: bool, args: A, get: impl Fn(&R, &A) -> V + 'static) -> Self {
        let a = Rc::new(args);
        KeyPath { get: Rc::new(move |r: &R| get(r, &a)), set: None, set_ref: None, root: root.into(), path: path.into(), chained }
    }

    /// A writable key path (`WritableKeyPath`): `set` writes through a mutable root.
    pub fn ts_writable<A: 'static>(root: &str, path: String, args: A, get: impl Fn(&R, &A) -> V + 'static, set: impl Fn(&mut R, &A, V) + 'static) -> Self {
        let a = Rc::new(args);
        let a2 = Rc::clone(&a);
        KeyPath {
            get: Rc::new(move |r: &R| get(r, &a)),
            set: Some(Rc::new(move |r: &mut R, v| set(r, &a2, v))),
            set_ref: None,
            root: root.into(),
            path: path.into(),
            chained: false,
        }
    }

    /// A reference-writable key path (`ReferenceWritableKeyPath`): `set` writes through a class
    /// reference, so it needs only the root's value.
    pub fn ts_reference_writable<A: 'static>(root: &str, path: String, args: A, get: impl Fn(&R, &A) -> V + 'static, set: impl Fn(&R, &A, V) + 'static) -> Self {
        let a = Rc::new(args);
        let a2 = Rc::clone(&a);
        let set_ref: RefSetter<R, V> = Rc::new(move |r: &R, v| set(r, &a2, v));
        let s = Rc::clone(&set_ref);
        let set: Setter<R, V> = Rc::new(move |r: &mut R, v| s(r, v));
        KeyPath { get: Rc::new(move |r: &R| get(r, &a)), set: Some(set), set_ref: Some(set_ref), root: root.into(), path: path.into(), chained: false }
    }

    /// `kp.appending(path: next)`: the path `self` then `next`. It can write what both can: a
    /// reference-writable part makes the whole path reference-writable when what follows it
    /// is writable, or when it is the last part.
    pub fn appending<W: 'static>(&self, next: &KeyPath<V, W>) -> KeyPath<R, W> {
        let (g1, g2) = (Rc::clone(&self.get), Rc::clone(&next.get));
        let get: Getter<R, W> = Rc::new(move |r: &R| g2(&g1(r)));
        let path: Rc<str> = format!("{}{}", self.path, next.path).into();
        let mut out = KeyPath { get, set: None, set_ref: None, root: Rc::clone(&self.root), path, chained: self.chained || next.chained };
        if out.chained {
            return out;
        }
        // the second part writes through a class reference: read the first, write into it
        if let Some(s2) = &next.set_ref {
            let (g1, s2) = (Rc::clone(&self.get), Rc::clone(s2));
            out.set_ref = Some(Rc::new(move |r: &R, w| s2(&g1(r), w)));
        } else if let Some(s2) = &next.set {
            // get the middle value, change it, write it back
            if let Some(s1) = &self.set_ref {
                let (g1, s1, s2) = (Rc::clone(&self.get), Rc::clone(s1), Rc::clone(s2));
                out.set_ref = Some(Rc::new(move |r: &R, w| {
                    let mut m = g1(r);
                    s2(&mut m, w);
                    s1(r, m)
                }));
            } else if let Some(s1) = &self.set {
                let (g1, s1, s2) = (Rc::clone(&self.get), Rc::clone(s1), Rc::clone(s2));
                out.set = Some(Rc::new(move |r: &mut R, w| {
                    let mut m = g1(r);
                    s2(&mut m, w);
                    s1(r, m)
                }));
            }
        }
        if let (Some(sr), None) = (&out.set_ref, &out.set) {
            let sr = Rc::clone(sr);
            out.set = Some(Rc::new(move |r: &mut R, w| sr(r, w)));
        }
        out
    }
}

impl<R, V> KeyPath<R, V> {
    /// `root[keyPath: self]`
    pub fn ts_get(&self, root: &R) -> V {
        (self.get)(root)
    }

    /// `root[keyPath: self] = v`, through a mutable root
    #[track_caller]
    pub fn ts_set(&self, root: &mut R, v: V) {
        match &self.set {
            Some(s) => s(root, v),
            None => panic!("{READ_ONLY}"),
        }
    }

    /// `root[keyPath: self] = v` for a reference-writable path: the root is not changed
    #[track_caller]
    pub fn ts_set_ref(&self, root: &R, v: V) {
        match &self.set_ref {
            Some(s) => s(root, v),
            None => panic!("{READ_ONLY}"),
        }
    }

    /// Swift's class of this key path
    pub fn kind(&self) -> KeyPathKind {
        match (&self.set, &self.set_ref) {
            (_, Some(_)) => KeyPathKind::ReferenceWritable,
            (Some(_), None) => KeyPathKind::Writable,
            (None, None) => KeyPathKind::ReadOnly,
        }
    }
}

/// The text of a path with subscript arguments: its pieces, joined.
#[inline]
pub fn ts_path(parts: &[&str]) -> String {
    parts.concat()
}

const READ_ONLY: &str = "Fatal error: cannot write through a read-only key path";

impl<R, V> PartialEq for KeyPath<R, V> {
    fn eq(&self, other: &Self) -> bool {
        self.root == other.root && self.path == other.path
    }
}

impl<R, V> Eq for KeyPath<R, V> {}

impl<R, V> Hash for KeyPath<R, V> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.root.hash(h);
        self.path.hash(h);
    }
}

impl<R, V> fmt::Debug for KeyPath<R, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.swift_description())
    }
}

impl<R, V> KeyPath<R, V> {
    /// Swift's description: `\Person.address?.city?`
    pub fn swift_description(&self) -> String {
        format!("\\{}{}{}", self.root, self.path, if self.chained { "?" } else { "" })
    }
}

impl<R, V> crate::SwiftDescription for KeyPath<R, V> {
    fn description(&self) -> String {
        self.swift_description()
    }
    fn debugDescription(&self) -> String {
        self.swift_description()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct P {
        a: (i64, String),
    }

    #[test]
    fn get_set_append() {
        let a: KeyPath<P, (i64, String)> = KeyPath::ts_writable("P", ".a".into(), (), |p: &P, _: &()| p.a.clone(), |p: &mut P, _: &(), v| p.a = v);
        let s: KeyPath<(i64, String), String> = KeyPath::ts_writable("(Int, String)", ".1".into(), (), |t: &(i64, String), _: &()| t.1.clone(), |t: &mut (i64, String), _: &(), v| t.1 = v);
        let as_ = a.appending(&s);
        let mut p = P { a: (1, "x".into()) };
        assert_eq!(as_.ts_get(&p), "x");
        as_.ts_set(&mut p, "y".into());
        assert_eq!(p.a.1, "y");
        assert!(as_.kind() == KeyPathKind::Writable);
        assert_eq!(as_.swift_description(), "\\P.a.1");
        assert!(as_ == a.appending(&s));
        let ro: KeyPath<(i64, String), i64> = KeyPath::ts_read_only("(Int, String)", ".0".into(), false, (), |t: &(i64, String), _: &()| t.0);
        assert!(ro.kind() == KeyPathKind::ReadOnly);
        assert!(a.appending(&ro).kind() == KeyPathKind::ReadOnly);
    }
}
