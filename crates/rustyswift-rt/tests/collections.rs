//! Collection API (#22), Set API (#46), Array/String `+` (#29, #24), called as lowered code does.

#![allow(clippy::useless_vec, clippy::borrow_deref_ref, clippy::needless_borrows_for_generic_args, clippy::just_underscores_and_digits, clippy::redundant_closure, clippy::unnecessary_literal_unwrap, non_snake_case, unused_parens, clippy::needless_borrow, clippy::bool_assert_comparison)]

use std::collections::{HashMap, HashSet};

use rustyswift_rt::prelude::*;

fn strs(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

fn set<T: Eq + std::hash::Hash, const N: usize>(xs: [T; N]) -> HashSet<T> {
    HashSet::from(xs)
}

// ---------------------------------------------------------------- Array(seq), Set(seq)

#[test]
fn array_init() {
    let xs: Vec<i64> = vec![1, 2, 3, 2];
    // Array(xs[1...2]): the subscript lowers to a slice place
    assert_eq!(::rustyswift_rt::ts_array(&*::rustyswift_rt::Subscript::ts_at(&xs, 1..=2)), vec![2, 3]);
    assert_eq!(::rustyswift_rt::ts_array(&(1..=3)), vec![1i64, 2, 3]);
    assert_eq!(::rustyswift_rt::ts_array(&(0..3)), vec![0i64, 1, 2]);
    assert_eq!(::rustyswift_rt::ts_array(&zip(vec![1i64], strs(&["a"]))).ts_count(), 1);
    assert_eq!(::rustyswift_rt::ts_array(&xs.reversed()), vec![2, 3, 2, 1]);
    assert_eq!(::rustyswift_rt::ts_array(&String::from("ab")), vec![::rustyswift_rt::Character::from_char('a'), ::rustyswift_rt::Character::from_char('b')]);
    let mut sorted = ::rustyswift_rt::ts_array(&::rustyswift_rt::ts_set(&xs));
    sorted.ts_sort();
    assert_eq!(sorted, vec![1, 2, 3]);
    assert_eq!(::rustyswift_rt::ts_array(&::rustyswift_rt::ts_set(&xs)).sorted(), vec![1, 2, 3]);
    assert_eq!(::rustyswift_rt::ts_set(&vec![1i64, 1, 2]).ts_count(), 2);
    assert_eq!(::rustyswift_rt::ts_set(&strs(&["a", "b", "a"])).ts_count(), 2);
    let d: HashMap<String, i64> = HashMap::from([(String::from("k"), 1)]);
    assert_eq!(::rustyswift_rt::ts_array(&d), vec![(String::from("k"), 1)]);
    assert_eq!(::rustyswift_rt::ts_array(&d.ts_keys()), strs(&["k"]));
    // the argument is borrowed: still usable
    assert_eq!(xs.ts_count(), 4);
}

// ---------------------------------------------------------------- sequence algorithms

#[test]
fn prefix_drop_while() {
    let xs: Vec<i64> = vec![1, 2, 3, 2];
    assert_eq!(xs.prefix__while(|__0| __0 < 3), vec![1, 2]);
    assert_eq!(xs.drop__while(|__0| __0 < 3), vec![3, 2]);
    assert_eq!(xs.prefix__while(|__0| __0 > 5), Vec::<i64>::new());
    assert_eq!((1..10).prefix__while(|__0| __0 * __0 < 20), vec![1i64, 2, 3, 4]);
    let s = String::from("aab");
    assert_eq!(s.prefix__while(|__0| __0 == "a"), "aa");
    assert_eq!(s.drop__while(|__0| __0 == "a"), "b");
    assert_eq!(xs.last__where(|__0| __0 < 3), Some(2));
}

#[test]
fn split() {
    let xs: Vec<i64> = vec![1, 2, 3, 2];
    assert_eq!(xs.split__separator(2).ts_count(), 2);
    assert_eq!(xs.split__separator(2), vec![vec![1], vec![3]]);
    assert_eq!(xs.split__separator_omittingEmptySubsequences(2, false), vec![vec![1], vec![3], vec![]]);
    assert_eq!(vec![0i64, 0, 1, 0].split__separator(0), vec![vec![1]]);
    assert_eq!(vec![0i64, 0, 1, 0].split__separator_omittingEmptySubsequences(0, false), vec![vec![], vec![], vec![1], vec![]]);
    assert_eq!(vec![1i64, 0, 2, 0, 3].split__separator_maxSplits(0, 1), vec![vec![1], vec![2, 0, 3]]);
    assert_eq!(xs.split__whereSeparator(|__0| __0 % 2 == 0), vec![vec![1], vec![3]]);
    let text = String::from("a b\nc  d");
    assert_eq!(text.split__whereSeparator(|__0| __0 == " " || __0 == "\n"), strs(&["a", "b", "c", "d"]));
    assert_eq!(String::from("a b").split__whereSeparator(|__0| __0 == " ").ts_count(), 2);
    assert_eq!(String::from("a,,b").split__separator_omittingEmptySubsequences(",", false), strs(&["a", "", "b"]));
    assert_eq!(String::from("a,b,c").split__separator_maxSplits(",", 1), strs(&["a", "b,c"]));
}

#[test]
fn reduce_into_and_friends() {
    let xs: Vec<i64> = vec![1, 2, 3, 2];
    // xs.reduce(into: 0) { $0 += $1 }: the accumulator is `&mut`
    assert_eq!(xs.reduce__into_(0, |__0, __1| *__0 += __1), 8);
    let (evens, odds) = xs.reduce__into_((Vec::<i64>::new(), Vec::<i64>::new()), |acc, n| {
        if n % 2 == 0 { acc.0.ts_append(n) } else { acc.1.ts_append(n) }
    });
    assert_eq!((evens, odds), (vec![2, 2], vec![1, 3]));
    let counts = strs(&["a", "b", "a"]).reduce__into_(HashMap::<String, i64>::new(), |__0, __1| {
        *__0.entry(__1).or_insert(0) += 1
    });
    assert_eq!(counts["a"], 2);
    assert_eq!(xs.enumerated().ts_map(|__0| __0.offset() * __0.element()), vec![0, 2, 6, 6]);
    assert_eq!(zip(xs.clone(), strs(&["a", "b"])).ts_map(|__0| __0.0), vec![1, 2]);
    assert_eq!(vec![vec![1i64], vec![2, 3]].flatMap(|__0| __0), vec![1, 2, 3]);
    assert_eq!(strs(&["1", "x", "3"]).compactMap(|__0| ::rustyswift_rt::ts_convert::<i64, _>(__0)), vec![1, 3]);
    assert_eq!(xs.sorted__by(|__0, __1| __0 > __1), vec![3, 2, 2, 1]);
    assert_eq!(xs.firstIndex__where(|__0| __0 > 1), Some(1));
    assert!(xs.allSatisfy(|__0| __0 > 0));
    assert_eq!((1..=7).chunks__ofCount(3), vec![vec![1i64, 2, 3], vec![4, 5, 6], vec![7]]);
    assert_eq!(vec![vec![1i64, 2], vec![3]].joined(), vec![1, 2, 3]);
    assert_eq!(vec![vec![1i64, 2], vec![3]].joined__separator(vec![0]), vec![1, 2, 0, 3]);
    assert_eq!(strs(&["a", "b"]).joined__separator("-"), "a-b");
}

#[test]
#[should_panic(expected = "count greater than 0")]
fn chunks_zero_traps() {
    let _ = vec![1i64].chunks__ofCount(0);
}

// ---------------------------------------------------------------- Dictionary

#[test]
fn dictionary_inits() {
    let d = HashMap::init__uniqueKeysWithValues(Vec::from([(1, String::from("a"))]));
    assert_eq!(d[&1], "a");
    let squares = HashMap::init__uniqueKeysWithValues((1..=4).ts_map(|__0| (__0, __0 * __0)));
    assert_eq!(squares[&3], 9i64);
    let g = HashMap::init__grouping_by(strs(&["aa", "b", "cc"]), |__0| __0.ts_count());
    assert_eq!(g[&2], strs(&["aa", "cc"]));
    assert_eq!(g[&1], strs(&["b"]));
    let m = HashMap::init___uniquingKeysWith(vec![("a", 1i64), ("a", 2), ("b", 5)], |__0, __1| __0 + __1);
    assert_eq!(m["a"], 3);
    assert_eq!(m["b"], 5);
}

#[test]
#[should_panic(expected = "Duplicate values for key")]
fn duplicate_keys_trap() {
    let _ = HashMap::init__uniqueKeysWithValues(vec![(1i64, 1i64), (1, 2)]);
}

#[test]
fn dictionary_merge_and_algorithms() {
    let mut m: HashMap<String, i64> = HashMap::from([(String::from("a"), 1)]);
    m.merge___uniquingKeysWith(HashMap::from([(String::from("a"), 2), (String::from("b"), 7)]), |__0, __1| __0 + __1);
    assert_eq!(m["a"], 3);
    assert_eq!(m["b"], 7);
    m.merge___uniquingKeysWith(vec![(String::from("b"), 1)], |old, _new| old);
    assert_eq!(m["b"], 7);
    let n = m.merging___uniquingKeysWith(HashMap::from([(String::from("c"), 0)]), |__0, _| __0);
    assert_eq!(n.ts_count(), 3);
    assert_eq!(m.ts_count(), 2);
    // keys / values are sortable Arrays; sorted(by:) on (key, value) pairs
    assert_eq!(m.ts_keys().sorted(), strs(&["a", "b"]));
    assert_eq!(m.ts_values().sorted(), vec![3, 7]);
    let ranked = m.sorted__by(|a, b| if a.value() != b.value() { a.value() > b.value() } else { a.key() < b.key() });
    assert_eq!(ranked.ts_map(|__0| __0.key()), strs(&["b", "a"]));
    assert_eq!(m.mapValues(|__0| __0 * 10)["a"], 30);
    assert_eq!(m.ts_filter(|__0| __0.value() > 5).ts_count(), 1);
    assert_eq!(m.min__by(|__0, __1| __0.value() < __1.value()).unwrap().key(), "a");
}

// ---------------------------------------------------------------- Set

#[test]
fn set_basics() {
    let mut s: HashSet<i64> = HashSet::from([1, 2, 3]);
    let (inserted, member) = s.ts_insert(2);
    assert_eq!((inserted, member), (false, 2));
    assert!(s.ts_insert(9).inserted());
    assert_eq!(s.ts_insert(10).memberAfterInsert(), 10);
    assert_eq!(s.ts_count(), 5);
    assert!(s.ts_contains(2));
    assert!(!s.ts_contains(&4));
    assert_eq!(s.ts_remove(9), Some(9));
    assert_eq!(s.ts_remove(9), None);
    assert_eq!(s.update__with(10), Some(10));
    assert_eq!(s.sorted(), vec![1, 2, 3, 10]);
    assert!(!s.isEmpty());
    s.removeAll();
    assert!(s.isEmpty());
    let mut t = set([4i64]);
    assert_eq!(t.popFirst(), Some(4));
    assert_eq!(t.popFirst(), None);
}

#[test]
fn set_algebra() {
    let s: HashSet<i64> = HashSet::from([1, 2, 3]);
    assert_eq!(s.ts_union(Vec::from([4])).sorted(), vec![1, 2, 3, 4]);
    assert_eq!(s.subtracting(Vec::from([1])).sorted(), vec![2, 3]);
    assert_eq!(s.ts_intersection(set([2, 3, 5])).sorted(), vec![2, 3]);
    assert_eq!(s.symmetricDifference(&set([3, 4])).sorted(), vec![1, 2, 4]);
    assert!(set([2i64, 3]).isSubset__of(&s));
    assert!(!set([2i64, 9]).isSubset__of(&s));
    assert!(set([2i64, 3]).isStrictSubset__of(&s));
    assert!(!s.isStrictSubset__of(&s));
    assert!(s.isSuperset__of(vec![1, 3]));
    assert!(s.isStrictSuperset__of(vec![1, 3]));
    assert!(s.isDisjoint__with(vec![7, 8]));
    assert!(!s.isDisjoint__with(1..=1));
    let mut m = s.clone();
    m.formUnion(5..7);
    assert_eq!(m.sorted(), vec![1, 2, 3, 5, 6]);
    m.subtract(vec![1, 5]);
    assert_eq!(m.sorted(), vec![2, 3, 6]);
    m.formIntersection(&s);
    assert_eq!(m.sorted(), vec![2, 3]);
    m.formSymmetricDifference(vec![3, 4]);
    assert_eq!(m.sorted(), vec![2, 4]);
}

#[test]
fn set_sequence() {
    let s: HashSet<String> = ::rustyswift_rt::ts_set(&strs(&["b", "a", "b"]));
    assert_eq!(s.ts_count(), 2);
    assert_eq!(s.sorted(), strs(&["a", "b"]));
    assert_eq!(s.ts_map(|__0| __0.ts_count()), vec![1, 1]);
    assert_eq!(s.ts_filter(|__0| __0 == "a").ts_count(), 1);
    assert_eq!(s.ts_min(), Some(String::from("a")));
    assert!(s.allSatisfy(|__0| __0.ts_count() == 1));
    assert!(s.contains__where(|__0| __0 == "b"));
    let mut seen = HashSet::<String>::new();
    for w in strs(&["x", "y", "x"]) {
        if !seen.ts_contains(&w) {
            seen.ts_insert(w);
        }
    }
    assert_eq!(seen.ts_count(), 2);
}

// ---------------------------------------------------------------- + and +=

#[test]
fn array_concat() {
    let mut xs: Vec<i64> = vec![1, 2];
    ::rustyswift_rt::ts_concat_assign(&mut xs, Vec::from([3]));
    let ys = ::rustyswift_rt::ts_concat(::rustyswift_rt::ts_concat(Vec::from([0]), &xs), Vec::from([4]));
    assert_eq!(ys, vec![0, 1, 2, 3, 4]);
    ::rustyswift_rt::ts_concat_assign(&mut xs, &*::rustyswift_rt::Subscript::ts_at(&ys, 3..5));
    assert_eq!(xs, vec![1, 2, 3, 3, 4]);
    let zs = ::rustyswift_rt::ts_concat(&*::rustyswift_rt::Subscript::ts_at(&ys, 0..2), Vec::from([9]));
    assert_eq!(zs, vec![0, 1, 9]);
    let borrowed = ::rustyswift_rt::ts_concat(&xs, &ys);
    assert_eq!(borrowed.ts_count(), 10);
    let head = 7i64;
    assert_eq!(::rustyswift_rt::ts_concat(Vec::from([head]), vec![8]), vec![7, 8]);
}

#[test]
fn string_concat() {
    let a = String::from("ab");
    let mut s = String::from("x");
    ::rustyswift_rt::ts_concat_assign(&mut s, &a);
    ::rustyswift_rt::ts_concat_assign(&mut s, format!("{}", 1));
    let t = ::rustyswift_rt::ts_concat(::rustyswift_rt::ts_concat(s.clone(), "!"), &a);
    assert_eq!(t, "xab1!ab");
    ::rustyswift_rt::ts_concat_assign(&mut s, ::rustyswift_rt::Character::from_char('c'));
    assert_eq!(s, "xab1c");
    assert_eq!(::rustyswift_rt::ts_concat(&a, a.clone()), "abab");
}

#[test]
fn plus_hook() {
    // a + b with unknown operand types: concatenation when it applies, else `Add`
    let xs: Vec<i64> = vec![1, 2];
    let ys = (&&::rustyswift_rt::Plus::new(Vec::from([0]), xs.clone())).ts_plus();
    assert_eq!(ys, vec![0, 1, 2]);
    let s = (&&::rustyswift_rt::Plus::new(String::from("a"), String::from("b"))).ts_plus();
    assert_eq!(s, "ab");
    let r = String::from("r");
    assert_eq!((&&::rustyswift_rt::Plus::new(s.clone(), &r)).ts_plus(), "abr");
    assert_eq!((&&::rustyswift_rt::Plus::new(1, 2)).ts_plus(), 3);
    let n: i64 = 40;
    assert_eq!((&&::rustyswift_rt::Plus::new(n, 2)).ts_plus(), 42i64);
    assert_eq!((&&::rustyswift_rt::Plus::new(1.5, 2.0)).ts_plus(), 3.5);
    let total = (&&::rustyswift_rt::Plus::new((&&::rustyswift_rt::Plus::new(xs.clone(), Vec::from([3]))).ts_plus(), xs.clone())).ts_plus();
    assert_eq!(total, vec![1, 2, 3, 1, 2]);

    let mut acc: Vec<i64> = vec![];
    (&&::rustyswift_rt::PlusAssign::new(&mut acc, Vec::from([5]))).ts_plus_assign();
    (&&::rustyswift_rt::PlusAssign::new(&mut acc, &xs)).ts_plus_assign();
    assert_eq!(acc, vec![5, 1, 2]);
    let mut text = String::new();
    (&&::rustyswift_rt::PlusAssign::new(&mut text, String::from("hi"))).ts_plus_assign();
    (&&::rustyswift_rt::PlusAssign::new(&mut text, "!")).ts_plus_assign();
    assert_eq!(text, "hi!");
    let mut k = 1i64;
    (&&::rustyswift_rt::PlusAssign::new(&mut k, 2)).ts_plus_assign();
    assert_eq!(k, 3);
    let mut f = 0.5f64;
    (&&::rustyswift_rt::PlusAssign::new(&mut f, 0.25)).ts_plus_assign();
    assert_eq!(f, 0.75);
}

#[test]
#[should_panic(expected = "overflow")]
fn plus_hook_traps_on_overflow() {
    let n = i64::MAX;
    let _ = (&&::rustyswift_rt::Plus::new(n, 1)).ts_plus();
}

// ───────────────────────────────────────────── OptionSet (#153)

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Perm {
    rawValue: u8,
}

impl rustyswift_rt::SwiftOptionSet for Perm {
    type RawValue = u8;
    fn ts_raw(&self) -> u8 {
        self.rawValue
    }
    fn ts_from_raw(raw: u8) -> Self {
        Perm { rawValue: raw }
    }
}

const R: Perm = Perm { rawValue: 1 };
const W: Perm = Perm { rawValue: 2 };
const X: Perm = Perm { rawValue: 4 };

#[test]
fn option_set_algebra() {
    let mut p: Perm = rustyswift_rt::SwiftOptionSet::ts_from_elems([R]);
    assert_eq!(p.insert(W), (true, W));
    assert_eq!(p.insert(W).0, false);
    assert_eq!(p.rawValue, 3);
    assert!(p.ts_contains(R) && !p.ts_contains(X));
    assert!(p.ts_contains(Perm { rawValue: 3 }));
    assert_eq!(p.ts_remove(X), None);
    assert_eq!(p.ts_remove(Perm { rawValue: 5 }), Some(R));
    assert_eq!(p, W);
    assert_eq!(p.update__with(W), Some(W));
    assert_eq!(p.update__with(X), None);
    assert_eq!(p.rawValue, 6);
    assert_eq!(p.ts_union(R).rawValue, 7);
    assert_eq!(p.ts_intersection(Perm { rawValue: 3 }), W);
    assert_eq!(p.symmetricDifference(Perm { rawValue: 3 }).rawValue, 5);
    assert_eq!(p.subtracting(W), X);
    assert!(W.isSubset__of(p) && p.isSuperset__of(X) && p.isDisjoint__with(R));
    let empty: Perm = rustyswift_rt::SwiftOptionSet::ts_from_elems([]);
    assert!(empty.isEmpty() && !p.isEmpty());
    p.formIntersection(X);
    assert_eq!(p, X);
    p.formSymmetricDifference(Perm { rawValue: 5 });
    assert_eq!(p, R);
    p.formUnion(W);
    p.subtract(R);
    assert_eq!(p, W);
}

#[test]
fn result_catching() {
    #[derive(Debug)]
    struct Boom;
    impl std::fmt::Display for Boom {
        fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("boom")
        }
    }
    impl std::error::Error for Boom {}
    let ok = rustyswift_rt::ts_result_catching(|| Ok(1));
    assert_eq!(ok.as_ref().ok(), Some(&1));
    let err: Result<i64, _> = rustyswift_rt::ts_result_catching(|| Err(Box::new(Boom) as Box<dyn std::error::Error>));
    let e = err.unwrap_err();
    assert_eq!(rustyswift_rt::SwiftDescription::description(&*e), "boom");
}

// ---------------------------------------------------------------- SequenceView (#372)

/// An `extension Sequence where Element == Int` member as the compiler lowers it.
fn total<S: rustyswift_rt::SequenceView<Element = i64>>(s: &S) -> i64 {
    rustyswift_rt::SequenceView::ts_reduce(s, 0, |a, b| a + b)
}

#[test]
fn sequence_view_reaches_every_sequence() {
    assert_eq!(total(&vec![1, 2, 3]), 6);
    assert_eq!(total(&(1i64..4)), 6);
    assert_eq!(total(&(1i64..=3)), 6);
    assert_eq!(total(&set([1, 2, 3])), 6);
    assert_eq!(total(&rustyswift_rt::AnySequence::new(vec![1, 2, 3])), 6);
    assert_eq!(total(&rustyswift_rt::AnyIterator::new(vec![1, 2, 3].into_iter())), 6);
    assert_eq!(total(&rustyswift_rt::SeqRef(&vec![1, 2, 3])), 6);
    let lazy = vec![1, 2, 3].lazy().ts_map(|x| x * 10);
    assert_eq!(total(&lazy), 60);
    let m: HashMap<i64, i64> = HashMap::from([(1, 10)]);
    assert_eq!(rustyswift_rt::SequenceView::ts_to_array(&m), vec![(1, 10)]);
    let text = String::from("héllo");
    assert_eq!(rustyswift_rt::SequenceView::ts_elems(&text).count(), 5);
    assert_eq!(rustyswift_rt::SequenceView::joined__separator(&strs(&["a", "b"]), "-"), "a-b");
    // the receiver is read in place and stays usable
    let r = 0i64..3;
    assert_eq!(rustyswift_rt::SequenceView::underestimatedCount(&r), 3);
    assert_eq!(total(&r), 3);
}
