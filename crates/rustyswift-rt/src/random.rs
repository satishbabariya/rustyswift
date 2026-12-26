//! Swift random numbers: `RandomNumberGenerator`, `SystemRandomNumberGenerator`,
//! `Int.random(in:)`, `Double.random(in:)`, `Bool.random()`, `randomElement()`,
//! `shuffled()` and `shuffle()`, each also with `using:` a generator.
//!
//! The algorithms are Swift's, so a seeded generator gives the values Swift gives:
//! `next(upperBound:)` is Lemire's multiply-and-reject method, a floating-point value in a
//! range scales a random significand, and `shuffle` is Swift's Fisher–Yates walk from the front.

use std::cell::Cell;

/// Swift `RandomNumberGenerator`: a source of uniformly distributed 64-bit values. A rustyswift
/// type that declares the conformance gets this trait, forwarding to its `mutating func next()`.
pub trait RandomNumberGenerator {
    /// Swift `next()`.
    fn next(&mut self) -> u64;
}

impl<G: RandomNumberGenerator + ?Sized> RandomNumberGenerator for &mut G {
    fn next(&mut self) -> u64 {
        (**self).next()
    }
}

/// Swift `SystemRandomNumberGenerator`: seeded once per thread from the operating system's
/// hash seed and the clock (Swift reads the system's entropy source; the values are
/// unpredictable either way, but not suitable for cryptography here).
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemRandomNumberGenerator;

impl SystemRandomNumberGenerator {
    /// Swift `SystemRandomNumberGenerator()`.
    pub fn init() -> Self {
        SystemRandomNumberGenerator
    }
    /// Swift `SystemRandomNumberGenerator()` (the lowering of a standard type's `T()`).
    pub fn new() -> Self {
        SystemRandomNumberGenerator
    }
}

thread_local! {
    static STATE: Cell<u64> = Cell::new(seed());
}

fn seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    if let Ok(d) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        h.write_u128(d.as_nanos());
    }
    h.write_usize(&h as *const _ as usize);
    h.finish()
}

impl RandomNumberGenerator for SystemRandomNumberGenerator {
    /// splitmix64 over a per-thread state.
    fn next(&mut self) -> u64 {
        STATE.with(|s| {
            let x = s.get().wrapping_add(0x9E37_79B9_7F4A_7C15);
            s.set(x);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        })
    }
}

/// Swift `next(upperBound:)` for an unsigned integer of `bits` bits: a value in `0..<upper`.
fn next_upper<G: RandomNumberGenerator + ?Sized>(g: &mut G, upper: u64, bits: u32) -> u64 {
    let mask = if bits == 64 { u64::MAX } else { (1u64 << bits) - 1 };
    let mul = |r: u64| (r as u128) * (upper as u128);
    let low = |m: u128| (m as u64) & mask;
    let mut m = mul(g.next() & mask);
    if low(m) < upper {
        let t = (0u64.wrapping_sub(upper) & mask) % upper;
        while low(m) < t {
            m = mul(g.next() & mask);
        }
    }
    (m >> bits) as u64
}

#[track_caller]
fn empty_range() -> ! {
    panic!("Fatal error: Can't get random value with an empty range")
}

/// Swift `T.random(in:)` and `T.random(in:using:)` for a range type `R` of `T`.
pub trait SwiftRandomIn<R>: Sized {
    /// Swift `random(in:)`.
    fn random__in(range: R) -> Self {
        Self::random__in_using(range, &mut SystemRandomNumberGenerator)
    }
    /// Swift `random(in:using:)`.
    fn random__in_using<G: RandomNumberGenerator + ?Sized>(range: R, g: &mut G) -> Self;
}

macro_rules! int_random {
    ($($t:ty, $u:ty);*) => {$(
        impl SwiftRandomIn<std::ops::Range<$t>> for $t {
            #[track_caller]
            fn random__in_using<G: RandomNumberGenerator + ?Sized>(r: std::ops::Range<$t>, g: &mut G) -> $t {
                if r.start >= r.end {
                    empty_range();
                }
                let delta = r.end.wrapping_sub(r.start) as $u;
                (r.start as $u).wrapping_add(next_upper(g, delta as u64, <$u>::BITS) as $u) as $t
            }
        }
        impl SwiftRandomIn<std::ops::RangeInclusive<$t>> for $t {
            #[track_caller]
            fn random__in_using<G: RandomNumberGenerator + ?Sized>(r: std::ops::RangeInclusive<$t>, g: &mut G) -> $t {
                let (lo, hi) = r.into_inner();
                if lo > hi {
                    empty_range();
                }
                let delta = hi.wrapping_sub(lo) as $u;
                if delta == <$u>::MAX {
                    return g.next() as $u as $t;
                }
                (lo as $u).wrapping_add(next_upper(g, delta as u64 + 1, <$u>::BITS) as $u) as $t
            }
        }
    )*};
}
int_random!(i64, u64; i32, u32; i16, u16; i8, u8; u64, u64; u32, u32; u16, u16; u8, u8; usize, usize);

macro_rules! float_random {
    ($($t:ty, $sig:expr, $raw:expr);*) => {$(
        impl SwiftRandomIn<std::ops::Range<$t>> for $t {
            #[track_caller]
            fn random__in_using<G: RandomNumberGenerator + ?Sized>(r: std::ops::Range<$t>, g: &mut G) -> $t {
                #[allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN bound is an empty range too
                if !(r.start < r.end) {
                    empty_range();
                }
                let delta = r.end - r.start;
                if !delta.is_finite() {
                    panic!("Fatal error: There is no uniform distribution on an infinite range");
                }
                loop {
                    // `significandBitCount + 1` random bits
                    let rand = g.next() & ((1u64 << ($sig + 1)) - 1);
                    let unit = rand as $t * (<$t>::EPSILON / 2.0);
                    let x = delta * unit + r.start;
                    if x != r.end {
                        return x;
                    }
                }
            }
        }
        impl SwiftRandomIn<std::ops::RangeInclusive<$t>> for $t {
            #[track_caller]
            fn random__in_using<G: RandomNumberGenerator + ?Sized>(r: std::ops::RangeInclusive<$t>, g: &mut G) -> $t {
                let (lo, hi) = r.into_inner();
                #[allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN bound is an empty range too
                if !(lo <= hi) {
                    empty_range();
                }
                let delta = hi - lo;
                if !delta.is_finite() {
                    panic!("Fatal error: There is no uniform distribution on an infinite range");
                }
                let max_sig = 1u64 << ($sig + 1);
                let rand = next_upper(g, max_sig + 1, $raw);
                if rand == max_sig {
                    return hi;
                }
                delta * (rand as $t * (<$t>::EPSILON / 2.0)) + lo
            }
        }
    )*};
}
float_random!(f64, 52, 64; f32, 23, 32);

/// Swift `Bool.random()` and `Bool.random(using:)`.
pub trait SwiftBoolRandom {
    /// Swift `random()`.
    fn random() -> bool {
        Self::random__using(&mut SystemRandomNumberGenerator)
    }
    /// Swift `random(using:)`.
    fn random__using<G: RandomNumberGenerator + ?Sized>(g: &mut G) -> bool;
}
impl SwiftBoolRandom for bool {
    fn random__using<G: RandomNumberGenerator + ?Sized>(g: &mut G) -> bool {
        (g.next() >> 17) & 1 == 0
    }
}

/// Swift `shuffle(using:)`: Fisher–Yates from the front, as Swift walks it.
pub(crate) fn shuffle_with<T, G: RandomNumberGenerator + ?Sized>(xs: &mut [T], g: &mut G) {
    let mut amount = xs.len() as i64;
    let mut i = 0usize;
    while amount > 1 {
        let r = i64::random__in_using(0..amount, g);
        amount -= 1;
        xs.swap(i, i + r as usize);
        i += 1;
    }
}

/// Swift's random collection members: `randomElement()`, `shuffled()`, `shuffle()`, each with
/// a `using:` variant. On `[T]` (so `Vec<T>`, slices) and on Swift ranges.
pub trait SwiftRandomElements {
    /// Swift `Element`.
    type Element;
    /// The elements, in order (a copy).
    fn ts_random_elems(&self) -> Vec<Self::Element>;
    /// Swift `randomElement()`.
    fn randomElement(&self) -> Option<Self::Element> {
        self.randomElement__using(&mut SystemRandomNumberGenerator)
    }
    /// Swift `randomElement(using:)`.
    fn randomElement__using<G: RandomNumberGenerator + ?Sized>(&self, g: &mut G) -> Option<Self::Element> {
        let mut v = self.ts_random_elems();
        if v.is_empty() {
            return None;
        }
        let i = i64::random__in_using(0..v.len() as i64, g);
        Some(v.swap_remove(i as usize))
    }
    /// Swift `shuffled()`.
    fn shuffled(&self) -> Vec<Self::Element> {
        self.shuffled__using(&mut SystemRandomNumberGenerator)
    }
    /// Swift `shuffled(using:)`.
    fn shuffled__using<G: RandomNumberGenerator + ?Sized>(&self, g: &mut G) -> Vec<Self::Element> {
        let mut v = self.ts_random_elems();
        shuffle_with(&mut v, g);
        v
    }
}

impl<T: Clone> SwiftRandomElements for [T] {
    type Element = T;
    fn ts_random_elems(&self) -> Vec<T> {
        self.to_vec()
    }
}

macro_rules! range_random {
    ($($R:ident),*) => {$(
        impl<T> SwiftRandomElements for std::ops::$R<T>
        where
            std::ops::$R<T>: Iterator<Item = T> + Clone,
        {
            type Element = T;
            fn ts_random_elems(&self) -> Vec<T> {
                self.clone().collect()
            }
        }
    )*};
}
range_random!(Range, RangeInclusive);

/// Swift `shuffle()` and `shuffle(using:)` on `[T]` (so `Vec<T>` and mutable slices).
pub trait SwiftShuffle {
    /// Swift `shuffle()`.
    fn shuffle(&mut self) {
        self.shuffle__using(&mut SystemRandomNumberGenerator)
    }
    /// Swift `shuffle(using:)`.
    fn shuffle__using<G: RandomNumberGenerator + ?Sized>(&mut self, g: &mut G);
}
impl<T> SwiftShuffle for [T] {
    fn shuffle__using<G: RandomNumberGenerator + ?Sized>(&mut self, g: &mut G) {
        shuffle_with(self, g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The generator of the stdlib probes: a 64-bit LCG.
    struct Lcg(u64);
    impl RandomNumberGenerator for Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            self.0
        }
    }

    #[test]
    fn ranges_stay_in_bounds() {
        let mut g = Lcg(1);
        for _ in 0..1000 {
            let x = i64::random__in_using(-3..=3, &mut g);
            assert!((-3..=3).contains(&x));
            let y = u8::random__in_using(250..=255, &mut g);
            assert!(y >= 250);
            let d = f64::random__in_using(1.0..2.0, &mut g);
            assert!((1.0..2.0).contains(&d));
            let f = f32::random__in_using(0.0..=1.0, &mut g);
            assert!((0.0..=1.0).contains(&f));
        }
    }

    #[test]
    fn shuffle_is_a_permutation() {
        let mut g = Lcg(42);
        let mut v: Vec<i64> = (0..50).collect();
        v.shuffle__using(&mut g);
        assert_ne!(v, (0..50).collect::<Vec<_>>());
        v.sort();
        assert_eq!(v, (0..50).collect::<Vec<_>>());
        assert!((1..=3).randomElement().is_some_and(|x| (1..=3).contains(&x)));
        assert_eq!(Vec::<i64>::new().randomElement(), None);
    }
}
