//! Element closures that borrow.
//!
//! `records.filter { $0.score > 90 }` hands each element to the closure. Swift passes a copy;
//! the generic methods of [`crate::sequence`] do the same, cloning every element. When the
//! compiler can show that a closure only reads its element parameter, it calls the `_ref`
//! form of the method instead. The closure then gets `&T`, and the method copies only what it
//! returns: the kept elements of `filter`, the found one of `first(where:)`. Elements are visited
//! in the same order, once each, so the closure's effects are unchanged.

/// The borrowing forms of the Array methods that take an element closure.
pub trait SwiftElementRef {
    /// The element type.
    type Elem;
    /// `map(_:)` with a closure that only reads its element.
    fn ts_map_ref<U, F: FnMut(&Self::Elem) -> U>(&self, f: F) -> Vec<U>;
    /// `compactMap(_:)` with a closure that only reads its element.
    fn compactMap_ref<U, F: FnMut(&Self::Elem) -> Option<U>>(&self, f: F) -> Vec<U>;
    /// `filter(_:)` with a predicate that only reads its element: copies the kept elements.
    fn ts_filter_ref<F: FnMut(&Self::Elem) -> bool>(&self, f: F) -> Vec<Self::Elem>;
    /// `reduce(_:_:)` with a combining closure that only reads its element.
    fn ts_reduce_ref<U, F: FnMut(U, &Self::Elem) -> U>(&self, initial: U, f: F) -> U;
    /// `forEach(_:)` with a closure that only reads its element.
    fn forEach_ref<F: FnMut(&Self::Elem)>(&self, f: F);
    /// `contains(where:)` with a predicate that only reads its element.
    fn contains__where_ref<F: FnMut(&Self::Elem) -> bool>(&self, f: F) -> bool;
    /// `allSatisfy(_:)` with a predicate that only reads its element.
    fn allSatisfy_ref<F: FnMut(&Self::Elem) -> bool>(&self, f: F) -> bool;
    /// `first(where:)` with a predicate that only reads its element: copies the one found.
    fn first__where_ref<F: FnMut(&Self::Elem) -> bool>(&self, f: F) -> Option<Self::Elem>;
    /// `count(where:)` with a predicate that only reads its element.
    fn count__where_ref<F: FnMut(&Self::Elem) -> bool>(&self, f: F) -> i64;
}

impl<T: Clone> SwiftElementRef for [T] {
    type Elem = T;
    fn ts_map_ref<U, F: FnMut(&T) -> U>(&self, f: F) -> Vec<U> {
        self.iter().map(f).collect()
    }
    fn compactMap_ref<U, F: FnMut(&T) -> Option<U>>(&self, f: F) -> Vec<U> {
        self.iter().filter_map(f).collect()
    }
    fn ts_filter_ref<F: FnMut(&T) -> bool>(&self, mut f: F) -> Vec<T> {
        self.iter().filter(|e| f(e)).cloned().collect()
    }
    fn ts_reduce_ref<U, F: FnMut(U, &T) -> U>(&self, initial: U, f: F) -> U {
        self.iter().fold(initial, f)
    }
    fn forEach_ref<F: FnMut(&T)>(&self, f: F) {
        self.iter().for_each(f)
    }
    fn contains__where_ref<F: FnMut(&T) -> bool>(&self, f: F) -> bool {
        self.iter().any(f)
    }
    fn allSatisfy_ref<F: FnMut(&T) -> bool>(&self, f: F) -> bool {
        self.iter().all(f)
    }
    fn first__where_ref<F: FnMut(&T) -> bool>(&self, mut f: F) -> Option<T> {
        self.iter().find(|e| f(e)).cloned()
    }
    fn count__where_ref<F: FnMut(&T) -> bool>(&self, mut f: F) -> i64 {
        self.iter().filter(|e| f(e)).count() as i64
    }
}

#[cfg(test)]
mod tests {
    use super::SwiftElementRef;

    #[test]
    fn borrowing_forms_visit_in_order_and_copy_only_results() {
        let xs = vec!["a".to_string(), "bb".into(), "ccc".into()];
        let mut seen = Vec::new();
        let kept = xs.ts_filter_ref(|s| {
            seen.push(s.len());
            s.len() != 2
        });
        assert_eq!(seen, [1, 2, 3]);
        assert_eq!(kept, ["a", "ccc"]);
        assert_eq!(xs.ts_map_ref(|s| s.len()), [1, 2, 3]);
        assert_eq!(xs.ts_reduce_ref(0, |a, s| a + s.len()), 6);
        assert_eq!(xs.first__where_ref(|s| s.len() > 1).as_deref(), Some("bb"));
        assert_eq!(xs.count__where_ref(|s| s.len() > 1), 2);
        assert!(xs.contains__where_ref(|s| s == "bb") && xs.allSatisfy_ref(|s| !s.is_empty()));
    }
}
