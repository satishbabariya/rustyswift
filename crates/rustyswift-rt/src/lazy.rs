//! Swift lazy sequences: `xs.lazy`, `(1...).lazy.map { … }.filter { … }`, and
//! `sequence(first:next:)` (#114).
//!
//! A [`Lazy`] wraps a Rust iterator. `map`, `filter`, `prefix`, `prefix(while:)`,
//! `dropFirst` and `compactMap` build a new lazy sequence and evaluate nothing.
//! The closures run only when the elements are read: `Array(seq)`, `first(where:)`,
//! `first`, `contains(where:)`, `reduce`, `forEach` or `for … in`. They may capture
//! mutable state, as in Swift.
//!
//! Deviation: reading a lazy sequence consumes it (the closures are `FnMut` and
//! may not be clonable). Reading one a second time traps.

use std::cell::RefCell;

/// A Swift lazy sequence over the iterator `I`.
pub struct Lazy<I> {
    it: RefCell<Option<I>>,
}

impl<I: Iterator> Lazy<I> {
    /// Wraps an iterator.
    pub fn new(it: I) -> Self {
        Lazy { it: RefCell::new(Some(it)) }
    }

    #[track_caller]
    fn take(self) -> I {
        match self.it.into_inner() {
            Some(it) => it,
            None => panic!("Fatal error: a lazy sequence was read a second time"),
        }
    }

    #[track_caller]
    fn take_ref(&self) -> I {
        match self.it.borrow_mut().take() {
            Some(it) => it,
            None => panic!("Fatal error: a lazy sequence was read a second time"),
        }
    }

    /// Swift `map(_:)`, lazily.
    pub fn ts_map<U, F: FnMut(I::Item) -> U>(self, f: F) -> Lazy<std::iter::Map<I, F>> {
        Lazy::new(self.take().map(f))
    }

    /// Swift `filter(_:)`, lazily.
    pub fn ts_filter<F: FnMut(I::Item) -> bool>(self, mut f: F) -> Lazy<impl Iterator<Item = I::Item>>
    where
        I::Item: Clone,
    {
        Lazy::new(self.take().filter(move |e| f(e.clone())))
    }

    /// Swift `compactMap(_:)`, lazily.
    pub fn compactMap<U, F: FnMut(I::Item) -> Option<U>>(self, f: F) -> Lazy<std::iter::FilterMap<I, F>> {
        Lazy::new(self.take().filter_map(f))
    }

    /// Swift `prefix(_:)`, lazily.
    pub fn prefix(self, n: i64) -> Lazy<std::iter::Take<I>> {
        Lazy::new(self.take().take(n.max(0) as usize))
    }

    /// Swift `prefix(while:)`, lazily.
    pub fn prefix__while<F: FnMut(I::Item) -> bool>(self, mut f: F) -> Lazy<impl Iterator<Item = I::Item>>
    where
        I::Item: Clone,
    {
        Lazy::new(self.take().take_while(move |e| f(e.clone())))
    }

    /// Swift `dropFirst(_:)`, lazily.
    pub fn dropFirst(self, n: i64) -> Lazy<std::iter::Skip<I>> {
        Lazy::new(self.take().skip(n.max(0) as usize))
    }

    /// Swift `first(where:)`: evaluates elements until one matches.
    #[track_caller]
    pub fn first__where<F: FnMut(I::Item) -> bool>(&self, mut f: F) -> Option<I::Item>
    where
        I::Item: Clone,
    {
        self.take_ref().find(|e| f(e.clone()))
    }

    /// Swift `first`.
    #[track_caller]
    pub fn first(&self) -> Option<I::Item> {
        self.take_ref().next()
    }

    /// Swift `first` (the name the compiler gives the property).
    #[track_caller]
    pub fn ts_first(&self) -> Option<I::Item> {
        self.take_ref().next()
    }

    /// Swift `contains(_:)`: evaluates elements until one is equal.
    #[track_caller]
    pub fn ts_contains<Q: std::borrow::Borrow<I::Item>>(&self, x: Q) -> bool
    where
        I::Item: PartialEq,
    {
        let x = x.borrow();
        self.take_ref().any(|e| &e == x)
    }

    /// Swift `contains(where:)`.
    #[track_caller]
    pub fn contains__where<F: FnMut(I::Item) -> bool>(&self, f: F) -> bool {
        self.take_ref().any(f)
    }

    /// Swift `reduce(_:_:)`.
    #[track_caller]
    pub fn reduce<A, F: FnMut(A, I::Item) -> A>(&self, init: A, f: F) -> A {
        self.take_ref().fold(init, f)
    }

    /// Swift `forEach(_:)`.
    #[track_caller]
    pub fn forEach<F: FnMut(I::Item)>(&self, f: F) {
        self.take_ref().for_each(f)
    }

    /// Swift `count` of a lazy collection (#384). A lazy `map` of a collection knows its count
    /// without calling the closure, as in Swift; a `filter` evaluates every element.
    #[track_caller]
    pub fn ts_count(&self) -> i64 {
        let it = self.take_ref();
        match it.size_hint() {
            (lo, Some(hi)) if lo == hi => lo as i64,
            _ => it.count() as i64,
        }
    }

    /// Swift `isEmpty` of a lazy collection (#384): evaluates at most the first element.
    #[track_caller]
    pub fn isEmpty(&self) -> bool {
        let mut it = self.take_ref();
        match it.size_hint() {
            (_, Some(0)) => true,
            (lo, _) if lo > 0 => false,
            _ => it.next().is_none(),
        }
    }
}

impl<I: Iterator> IntoIterator for Lazy<I> {
    type Item = I::Item;
    type IntoIter = I;
    fn into_iter(self) -> I {
        self.take()
    }
}

impl<I: Iterator> crate::sequence::ToSwiftArray for Lazy<I> {
    type Element = I::Item;
    #[track_caller]
    fn ts_to_array(&self) -> Vec<I::Item> {
        self.take_ref().collect()
    }
}

/// Swift `.lazy` on any sequence (an Array, a range, `1...`): the elements are copied, as Swift
/// copies the base sequence.
pub trait SwiftLazy {
    /// The iterator the lazy sequence reads.
    type Iter: Iterator;
    /// Swift `lazy`.
    fn lazy(&self) -> Lazy<Self::Iter>;
}

impl<S: IntoIterator + Clone> SwiftLazy for S {
    type Iter = S::IntoIter;
    fn lazy(&self) -> Lazy<S::IntoIter> {
        Lazy::new(self.clone().into_iter())
    }
}

/// Swift `sequence(first:next:)`: `first`, then `next` applied to each element until it returns
/// `nil`. Lazy, so an unbounded sequence is fine as long as only a prefix is read.
pub fn sequence__first_next<T: Clone, F: FnMut(T) -> Option<T>>(first: T, mut next: F) -> Lazy<impl Iterator<Item = T>> {
    Lazy::new(std::iter::successors(Some(first), move |x| next(x.clone())))
}

/// `sequence(first: x) { … }` (a trailing `next` closure).
pub fn sequence__first_<T: Clone, F: FnMut(T) -> Option<T>>(first: T, next: F) -> Lazy<impl Iterator<Item = T>> {
    sequence__first_next(first, next)
}

/// Swift `repeatElement(_:count:)`, as an Array.
pub fn repeatElement___count<T: Clone>(element: T, count: i64) -> Vec<T> {
    vec![element; count.max(0) as usize]
}

/// Reading a lazy sequence through an `extension Sequence` member consumes it, as `for … in` does.
impl<I: Iterator> crate::sequence::SequenceView for Lazy<I>
where
    I::Item: Clone + 'static,
{
    type Element = I::Item;
    fn ts_elems(&self) -> impl Iterator<Item = I::Item> + '_ {
        self.take_ref()
    }
}

/// `return self` in an `extension Sequence` member on a lazy sequence: the remaining elements
/// move to the result, so the receiver has been read (as after `for … in`).
impl<I: Iterator> crate::sequence::SeqCopy for Lazy<I> {
    #[track_caller]
    fn ts_seq_copy(&self) -> Self {
        Lazy::new(self.take_ref())
    }
}

/// Every other `Sequence` algorithm (`joined(separator:)`, `sorted()`, `max()`, `enumerated()`,
/// …) reads a lazy sequence's elements (consuming it, like the methods above).
impl<I: Iterator> crate::sequence::SwiftElements<crate::sequence::kind::Custom> for Lazy<I> {
    type Element = I::Item;
    #[track_caller]
    fn ts_elems(&self) -> impl Iterator<Item = I::Item> + '_ {
        self.take_ref()
    }
}
impl<I: Iterator> crate::sequence::UserSequence for Lazy<I> {}
