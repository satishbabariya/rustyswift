//! Swift `Dictionary` (`HashMap<K, V>`).

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;

use crate::sequence::seq_core;

/// Swift `Dictionary` API on `HashMap<K, V>`.
pub trait SwiftDictionary {
    /// Swift `Key`.
    type Key;
    /// Swift `Value`.
    type Value;
    /// Swift `count` (renamed).
    fn ts_count(&self) -> i64;
    /// Swift `isEmpty`.
    fn isEmpty(&self) -> bool;
    /// Swift `keys` (renamed: collides with `HashMap::keys`). An Array of cloned keys, in hash order.
    fn ts_keys(&self) -> Vec<Self::Key>
    where
        Self::Key: Clone;
    /// Swift `values` (renamed: collides with `HashMap::values`). An Array of cloned values, in hash order.
    fn ts_values(&self) -> Vec<Self::Value>
    where
        Self::Value: Clone;
    /// Swift `updateValue(_:forKey:)`: returns the old value.
    fn updateValue___forKey(&mut self, v: Self::Value, k: Self::Key) -> Option<Self::Value>;
    /// Swift `removeValue(forKey:)`: returns the removed value. Accepts `K` or `&K`.
    fn removeValue__forKey<Q: Borrow<Self::Key>>(&mut self, k: Q) -> Option<Self::Value>;
    /// Swift `removeAll()`.
    fn removeAll(&mut self);
    /// Swift `filter(_:)` on a Dictionary, which returns a Dictionary. The closure gets a `(key, value)` clone.
    fn ts_filter<F: FnMut((Self::Key, Self::Value)) -> bool>(&self, f: F) -> HashMap<Self::Key, Self::Value>
    where
        Self::Key: Clone,
        Self::Value: Clone;
    /// Swift `mapValues(_:)`. The closure gets a clone of each value.
    fn mapValues<U, F: FnMut(Self::Value) -> U>(&self, f: F) -> HashMap<Self::Key, U>
    where
        Self::Key: Clone,
        Self::Value: Clone;
    /// Swift `compactMapValues(_:)`.
    fn compactMapValues<U, F: FnMut(Self::Value) -> Option<U>>(&self, f: F) -> HashMap<Self::Key, U>
    where
        Self::Key: Clone,
        Self::Value: Clone;
}

impl<K: Eq + Hash, V> SwiftDictionary for HashMap<K, V> {
    type Key = K;
    type Value = V;
    fn ts_count(&self) -> i64 {
        self.len() as i64
    }
    fn isEmpty(&self) -> bool {
        self.is_empty()
    }
    fn ts_keys(&self) -> Vec<K>
    where
        K: Clone,
    {
        self.keys().cloned().collect()
    }
    fn ts_values(&self) -> Vec<V>
    where
        V: Clone,
    {
        self.values().cloned().collect()
    }
    fn updateValue___forKey(&mut self, v: V, k: K) -> Option<V> {
        self.insert(k, v)
    }
    fn removeValue__forKey<Q: Borrow<K>>(&mut self, k: Q) -> Option<V> {
        self.remove(k.borrow())
    }
    fn removeAll(&mut self) {
        self.clear()
    }
    fn ts_filter<F: FnMut((K, V)) -> bool>(&self, mut f: F) -> HashMap<K, V>
    where
        K: Clone,
        V: Clone,
    {
        self.iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .filter(|kv| f(kv.clone()))
            .collect()
    }
    fn mapValues<U, F: FnMut(V) -> U>(&self, mut f: F) -> HashMap<K, U>
    where
        K: Clone,
        V: Clone,
    {
        self.iter().map(|(k, v)| (k.clone(), f(v.clone()))).collect()
    }
    fn compactMapValues<U, F: FnMut(V) -> Option<U>>(&self, mut f: F) -> HashMap<K, U>
    where
        K: Clone,
        V: Clone,
    {
        self.iter()
            .filter_map(|(k, v)| f(v.clone()).map(|u| (k.clone(), u)))
            .collect()
    }
}

/// Swift `Sequence` algorithms over a Dictionary's `(key, value)` elements
/// (cloned): `ts_map`, `forEach`, `sorted(by:)`, `max(by:)`, `first`,
/// `contains(where:)`, `reduce`, … Use `.key`/`.value` (→ `key()`/`value()`,
/// see [`SwiftPair`](crate::tuple::SwiftPair)) or `.0`/`.1` in closures.
pub trait SwiftDictionarySequence {
    /// Swift `Element` (`(key: K, value: V)` → `(K, V)`).
    type Element;
    /// Cloned `(key, value)` pairs, in hash order.
    fn ts_elems(&self) -> impl Iterator<Item = Self::Element> + '_;
    seq_core!();
}

impl<K: Clone, V: Clone> SwiftDictionarySequence for HashMap<K, V> {
    type Element = (K, V);
    fn ts_elems(&self) -> impl Iterator<Item = (K, V)> + '_ {
        self.iter().map(|(k, v)| (k.clone(), v.clone()))
    }
}
