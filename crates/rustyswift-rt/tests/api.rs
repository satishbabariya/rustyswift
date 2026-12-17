//! Calls the runtime the way lowered rustyswift code does: only the prelude glob
//! is imported, Swift names are used as (renamed/mangled) methods, closures are
//! unannotated (`|__0| …`), integers are `i64` and subscripts use fully
//! qualified `::rustyswift_rt::…` paths.

// The code mirrors what the compiler emits, so several style lints do not apply.
#![allow(non_snake_case, unused_parens)]
// the Foundation-style APIs are deprecated (#427) and still tested here
#![allow(deprecated)]
#![allow(
    clippy::just_underscores_and_digits,
    clippy::needless_borrows_for_generic_args,
    clippy::needless_borrow,
    clippy::ptr_arg,
    clippy::borrow_deref_ref,
    clippy::unnecessary_lazy_evaluations,
    clippy::unnecessary_literal_unwrap,
    clippy::redundant_closure,
    clippy::explicit_auto_deref,
    clippy::map_identity,
    clippy::useless_vec
)]

use std::collections::HashMap;
use std::fmt::Display;

use rustyswift_rt::prelude::*;

fn strs(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

// ---------------------------------------------------------------- arrays

#[test]
fn array_properties() {
    let xs: Vec<i64> = vec![3, 1, 2];
    assert_eq!(xs.ts_count(), 3);
    assert!(!xs.isEmpty());
    assert!(Vec::<i64>::new().isEmpty());
    assert_eq!(xs.ts_first(), Some(3));
    assert_eq!(xs.ts_last(), Some(2));
    assert_eq!(Vec::<i64>::new().ts_first(), None);
    assert_eq!(xs.indices(), 0..3);
    assert_eq!(xs.startIndex(), 0);
    assert_eq!(xs.endIndex(), 3);
    assert_eq!(xs.ts_min(), Some(1));
    assert_eq!(xs.ts_max(), Some(3));
    assert!(xs.ts_capacity() >= 3);
}

#[test]
fn array_algorithms() {
    let xs = vec![1i64, 2, 3, 4, 5];
    assert_eq!(xs.ts_map(|__0| __0 * 2), vec![2, 4, 6, 8, 10]);
    assert_eq!(xs.ts_filter(|__0| __0 > 2), vec![3, 4, 5]);
    assert_eq!(xs.ts_filter(|__0| __0 % 2 == 0), vec![2, 4]);
    assert_eq!(xs.ts_reduce(0, |__0, __1| __0 + __1), 15);
    assert_eq!(xs.reduce__into_(Vec::new(), |__0, __1| __0.ts_append(__1 * 10)), vec![10, 20, 30, 40, 50]);
    assert_eq!(xs.compactMap(|__0| if __0 % 2 == 1 { Some(__0) } else { None }), vec![1, 3, 5]);
    assert_eq!(xs.flatMap(|__0| vec![__0, __0]).ts_count(), 10);
    assert_eq!(xs.enumerated()[1], (1, 2));
    assert!(xs.contains__where(|__0| __0 == 4));
    assert!(xs.allSatisfy(|__0| __0 > 0));
    assert_eq!(xs.first__where(|__0| __0 > 3), Some(4));
    assert_eq!(xs.firstIndex__where(|__0| __0 > 3), Some(3));
    assert_eq!(xs.lastIndex__where(|__0| __0 < 3), Some(1));
    assert_eq!(xs.count__where(|__0| __0 > 1), 4);
    assert!(xs.ts_contains(3));
    assert!(!xs.ts_contains(9));
    let three = 3i64;
    assert!(xs.ts_contains(&three)); // `borrow three`
    assert_eq!(xs.firstIndex__of(4), Some(3));
    assert_eq!(xs.index__of(9), None);
    assert_eq!(xs.lastIndex__of(1), Some(0));
    assert!(xs.starts__with(vec![1, 2]));
    assert!(!xs.starts__with(vec![2]));
    assert!(xs.elementsEqual(vec![1, 2, 3, 4, 5]));
    assert_eq!(xs.reversed(), vec![5, 4, 3, 2, 1]);
    assert_eq!(xs.prefix(2), vec![1, 2]);
    assert_eq!(xs.prefix(99), xs);
    assert_eq!(xs.suffix(2), vec![4, 5]);
    assert_eq!(xs.dropFirst(), vec![2, 3, 4, 5]);
    assert_eq!(xs.dropLast(), vec![1, 2, 3, 4]);
    assert_eq!(xs.ts_dropFirst_1(3), vec![4, 5]);
    assert_eq!(xs.ts_dropLast_1(3), vec![1, 2]);
    let mut seen = Vec::new();
    xs.forEach(|__0| seen.push(__0));
    assert_eq!(seen, xs);
    // the receiver is still usable (Swift copy semantics)
    assert_eq!(xs.ts_count(), 5);
}

#[test]
fn sorting() {
    let xs = vec![3i64, 1, 2];
    assert_eq!(xs.sorted(), vec![1, 2, 3]);
    assert_eq!(xs.sorted__by(|__0, __1| __0 > __1), vec![3, 2, 1]);
    let ds = vec![2.5f64, -1.0, 0.5];
    assert_eq!(ds.sorted(), vec![-1.0, 0.5, 2.5]);
    let mut ms = ds.clone();
    ms.ts_sort();
    assert_eq!(ms, vec![-1.0, 0.5, 2.5]);
    ms.sort__by(|__0, __1| __0 > __1);
    assert_eq!(ms, vec![2.5, 0.5, -1.0]);
    ms.reverse(); // native [T]::reverse
    assert_eq!(ms, vec![-1.0, 0.5, 2.5]);
    let names = strs(&["bob", "al", "carol"]);
    assert_eq!(names.ts_min(), Some("al".to_string()));
    assert_eq!(names.min__by(|__0, __1| __0.ts_count() < __1.ts_count()), Some("al".to_string()));
    assert_eq!(names.max__by(|__0, __1| __0.ts_count() < __1.ts_count()), Some("carol".to_string()));
    // stability + first-of-equals like Swift
    let ps = vec![(1i64, 'a'), (0, 'b'), (1, 'c')];
    assert_eq!(ps.sorted__by(|__0, __1| __0.0 < __1.0), vec![(0, 'b'), (1, 'a'), (1, 'c')]);
    assert_eq!(ps.max__by(|__0, __1| __0.0 < __1.0), Some((1, 'a')));
}

#[derive(Clone, Debug, PartialEq)]
struct Person {
    name: String,
    age: i64,
}

#[test]
fn closures_take_owned_clones() {
    let people = vec![
        Person { name: "Ann".into(), age: 30 },
        Person { name: "Bo".into(), age: 20 },
    ];
    // `{ $0.name }` moves out of the clone: fine.
    assert_eq!(people.ts_map(|__0| __0.name), strs(&["Ann", "Bo"]));
    assert_eq!(people.ts_filter(|__0| __0.age > 25).ts_count(), 1);
    assert_eq!(people.sorted__by(|__0, __1| __0.age < __1.age)[0].name, "Bo");
    assert_eq!(people.ts_map(|__0| __0.age).ts_reduce(0, |__0, __1| __0 + __1), 50);
    assert_eq!(people.ts_count(), 2);
}

#[test]
fn array_mutation() {
    let mut xs: Vec<i64> = Vec::new();
    xs.ts_append(1);
    xs.ts_append(2);
    xs.append__contentsOf(vec![3, 4]);
    xs.insert___at(0, 0);
    xs.insert___at(5, 5);
    assert_eq!(xs, vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(xs.remove__at(1), 1);
    assert_eq!(xs.removeFirst(), 0);
    assert_eq!(xs.removeLast(), 5);
    assert_eq!(xs.popLast(), Some(4));
    assert_eq!(xs, vec![2, 3]);
    xs.swapAt(0, 1);
    assert_eq!(xs, vec![3, 2]);
    xs.append__contentsOf(vec![7, 8, 9]);
    xs.ts_removeFirst_1(2);
    xs.ts_removeLast_1(1);
    assert_eq!(xs, vec![7, 8]);
    xs.removeAll__where(|__0| __0 == 7);
    assert_eq!(xs, vec![8]);
    xs.reserveCapacity(100);
    assert!(xs.ts_capacity() >= 100);
    xs.removeAll();
    assert!(xs.isEmpty());
    assert_eq!(xs.popLast(), None);
    let zs: Vec<i64> = Vec::init__repeating_count(0, 3);
    assert_eq!(zs, vec![0, 0, 0]);
    assert_eq!(String::init__repeating_count(String::from("ab"), 2), "abab");
    assert_eq!(String::init__repeating_count('x', 3), "xxx");
}

#[test]
#[should_panic(expected = "Index out of range")]
fn remove_at_out_of_range() {
    let mut xs = vec![1i64];
    xs.remove__at(1);
}

#[test]
#[should_panic(expected = "Can't remove last element from an empty collection")]
fn remove_last_empty() {
    let mut xs: Vec<i64> = vec![];
    xs.removeLast();
}

#[test]
fn non_clone_elements_still_have_count() {
    struct NoClone;
    let xs = vec![NoClone, NoClone];
    assert_eq!(xs.ts_count(), 2);
    assert!(!xs.isEmpty());
}

#[test]
fn joined() {
    let words = strs(&["a", "b", "c"]);
    assert_eq!(words.joined(), "abc");
    assert_eq!(words.joined__separator(String::from(", ")), "a, b, c");
    assert_eq!(vec!["x", "y"].joined__separator("-"), "x-y");
    assert_eq!(Vec::<String>::new().joined__separator(","), "");
}

#[test]
fn borrowed_and_array_receivers() {
    fn takes_borrow(xs: &Vec<i64>) -> (i64, Vec<i64>, bool) {
        (xs.ts_count(), xs.ts_map(|__0| __0 + 1), xs.ts_contains(2))
    }
    assert_eq!(takes_borrow(&vec![1, 2]), (2, vec![2, 3], true));
    let arr = [5i64, 6, 7];
    assert_eq!(arr.ts_count(), 3);
    assert_eq!(arr.ts_filter(|__0| __0 > 5), vec![6, 7]);
    let xs = vec![1i64, 2, 3, 4];
    let slice: &[i64] = &xs[1..3];
    assert_eq!(slice.ts_first(), Some(2));
    assert!(slice.ts_contains(3));
}

// ---------------------------------------------------------------- ranges / iterators

#[test]
fn ranges() {
    let r = 0i64..5;
    assert_eq!(r.ts_map(|__0| __0 * __0), vec![0, 1, 4, 9, 16]);
    assert_eq!(r.ts_count(), 5); // r still usable
    assert_eq!((1i64..=5).ts_reduce(0, |__0, __1| __0 + __1), 15);
    assert_eq!((1i64..=5).ts_filter(|__0| __0 % 2 == 0), vec![2, 4]);
    assert!((0i64..10).ts_contains(9));
    assert!(!(0i64..10).ts_contains(10));
    assert_eq!((0i64..10).ts_min(), Some(0));
    assert_eq!((0i64..10).ts_max(), Some(9));
    assert_eq!((0i64..10).ts_first(), Some(0));
    assert_eq!((0i64..10).ts_last(), Some(9));
    assert_eq!((0i64..3).reversed(), vec![2, 1, 0]);
    assert_eq!((0i64..3).enumerated(), vec![(0, 0), (1, 1), (2, 2)]);
    assert!((0i64..0).isEmpty());
    assert_eq!((1i64..=3).ts_count(), 3);
    let mut total = 0;
    (1i64..=4).forEach(|__0| total += __0);
    assert_eq!(total, 10);
    assert_eq!((0i64..4).sorted__by(|__0, __1| __0 > __1), vec![3, 2, 1, 0]);
    // Rust iterators too
    let xs = vec![1i64, 2, 3];
    assert_eq!(xs.iter().ts_map(|__0| __0 * 10), vec![10, 20, 30]);
    assert_eq!("abc".chars().ts_count(), 3);
}

// ---------------------------------------------------------------- strings

#[test]
fn strings() {
    let s = String::from("Hello, World");
    assert_eq!(s.ts_count(), 12);
    assert!(!s.isEmpty());
    assert!(String::new().isEmpty());
    assert_eq!(s.uppercased(), "HELLO, WORLD");
    assert_eq!(s.lowercased(), "hello, world");
    assert!(s.hasPrefix(String::from("Hell")));
    assert!(s.hasSuffix("World"));
    assert!(s.ts_contains(String::from("lo, W")));
    assert!(s.ts_contains('W'));
    assert!(!s.ts_contains("xyz"));
    assert!(s.starts__with("Hello"));
    assert_eq!(s.ts_first(), Some(Character::from('H')));
    assert_eq!(s.ts_last(), Some(Character::from('d')));
    assert_eq!(s.reversed(), "dlroW ,olleH");
    assert_eq!(s.prefix(5), "Hello");
    assert_eq!(s.suffix(5), "World");
    assert_eq!(s.dropFirst(), "ello, World");
    assert_eq!(s.dropLast(), "Hello, Worl");
    assert_eq!(s.ts_dropFirst_1(7), "World");
    assert_eq!(s.ts_dropLast_1(7), "Hello");
    assert_eq!(s.ts_filter(|__0| __0.isUppercase()), "HW");
    assert_eq!(s.ts_map(|__0| __0.isLetter()).ts_filter(|__0| __0).ts_count(), 10);
    assert_eq!(s.firstIndex__of('o'), Some(4));
    assert_eq!(s.enumerated()[1], (1, Character::from('e')));
    assert_eq!("cab".to_string().sorted(), vec!['a', 'b', 'c']);
    assert_eq!("a b  c".to_string().split__separator(' '), strs(&["a", "b", "c"]));
    assert_eq!("a,b,,c".to_string().split__separator(String::from(",")), strs(&["a", "b", "c"]));
    assert_eq!("a,b,,c".to_string().components__separatedBy(","), strs(&["a", "b", "", "c"]));
    assert_eq!(s.replacingOccurrences__of_with("World", String::from("rustyswift")), "Hello, rustyswift");
    assert!(s.contains__where(|__0| __0 == ','));
    assert_eq!(s.count__where(|__0| __0 == 'l'), 3);
    // a `str` receiver works too (no inherent `str::contains` interference)
    let r: &str = "abc";
    assert!(r.ts_contains(String::from("b")));
    // Unicode: counts characters (grapheme clusters), not bytes or scalars
    assert_eq!("héllo".to_string().ts_count(), 5);
    assert_eq!("he\u{301}llo".to_string().ts_count(), 5);
}

#[test]
fn string_mutation() {
    let mut s = String::from("ab");
    s.ts_append(String::from("cd"));
    s.ts_append('e');
    s.append__contentsOf("fg");
    assert_eq!(s, "abcdefg");
    assert_eq!(s.removeLast(), 'g');
    assert_eq!(s.removeFirst(), 'a');
    assert_eq!(s.popLast(), Some(Character::from('f')));
    s.removeAll();
    assert!(s.isEmpty());
    assert_eq!(s.popLast(), None);
}

#[test]
fn characters() {
    assert!('7'.isNumber());
    assert!('a'.isLetter());
    assert!(' '.isWhitespace());
    assert!('\n'.isNewline());
    assert!('A'.isUppercase());
    assert!('a'.isLowercase());
    assert!('!'.isPunctuation());
    assert!('a'.isASCII());
    assert!('f'.isHexDigit());
    assert_eq!('A'.asciiValue(), Some(65));
    assert_eq!('é'.asciiValue(), None);
    assert_eq!('7'.wholeNumberValue(), Some(7));
    assert_eq!('x'.wholeNumberValue(), None);
    assert_eq!('f'.hexDigitValue(), Some(15));
    assert_eq!('a'.uppercased(), "A");
    assert_eq!('ß'.uppercased(), "SS");
    assert_eq!('Q'.lowercased(), "q");
}

// ---------------------------------------------------------------- dictionaries

fn sample_dict() -> HashMap<String, i64> {
    let mut d = HashMap::new();
    d.insert("a".to_string(), 1);
    d.insert("b".to_string(), 2);
    d
}

#[test]
fn dictionaries() {
    let mut d = sample_dict();
    assert_eq!(d.ts_count(), 2);
    assert!(!d.isEmpty());
    assert_eq!(d.ts_keys().sorted(), strs(&["a", "b"]));
    assert_eq!(d.ts_values().sorted(), vec![1, 2]);
    assert_eq!(d.updateValue___forKey(10, "a".to_string()), Some(1));
    assert_eq!(d.updateValue___forKey(3, "c".to_string()), None);
    assert_eq!(d.removeValue__forKey("c".to_string()), Some(3));
    let key = "zzz".to_string();
    assert_eq!(d.removeValue__forKey(&key), None);
    assert_eq!(d.ts_filter(|__0| __0.1 > 5).ts_count(), 1);
    assert_eq!(d.mapValues(|__0| __0 * 2)["a"], 20);
    assert_eq!(d.compactMapValues(|__0| if __0 > 5 { Some(__0) } else { None }).ts_count(), 1);
    // sequence algorithms over (key, value)
    let sorted = d.sorted__by(|__0, __1| __0.key() < __1.key());
    assert_eq!(sorted, vec![("a".to_string(), 10), ("b".to_string(), 2)]);
    assert_eq!(d.ts_map(|__0| __0.value()).sorted(), vec![2, 10]);
    assert_eq!(d.max__by(|__0, __1| __0.value() < __1.value()).unwrap().key(), "a");
    assert!(d.contains__where(|__0| __0.key() == "b" && __0.value() > 1));
    assert_eq!(d.ts_reduce(0, |__0, __1| __0 + __1.1), 12);
    let mut n = 0;
    d.forEach(|__0| n += __0.value());
    assert_eq!(n, 12);
    d.removeAll();
    assert!(d.isEmpty());
}

#[test]
fn enumerated_offsets() {
    let xs = strs(&["x", "y"]);
    let e = xs.enumerated();
    assert_eq!(e[1].offset(), 1);
    assert_eq!(e[1].element(), "y");
}

// ---------------------------------------------------------------- subscripts

#[test]
fn array_subscripts() {
    let mut xs = vec![10i64, 20, 30, 40];
    assert_eq!(*::rustyswift_rt::Subscript::ts_at(&xs, 0), 10);
    let i = 2i64;
    assert_eq!(*::rustyswift_rt::Subscript::ts_at(&xs, i), 30);
    *::rustyswift_rt::Subscript::ts_at_mut(&mut xs, 1) = 21;
    *::rustyswift_rt::Subscript::ts_at_mut(&mut xs, 1) += 1;
    assert_eq!(xs[1], 22);
    // slices by every range kind
    assert_eq!(::rustyswift_rt::Subscript::ts_at(&xs, 1..3), &[22, 30]);
    assert_eq!(::rustyswift_rt::Subscript::ts_at(&xs, 1..=3), &[22, 30, 40]);
    assert_eq!(::rustyswift_rt::Subscript::ts_at(&xs, 2..), &[30, 40]);
    assert_eq!(::rustyswift_rt::Subscript::ts_at(&xs, ..1), &[10]);
    assert_eq!(::rustyswift_rt::Subscript::ts_at(&xs, ..=1), &[10, 22]);
    assert_eq!(::rustyswift_rt::Subscript::ts_at(&xs, ..).len(), 4);
    // method calls on a slice place
    assert_eq!((*::rustyswift_rt::Subscript::ts_at(&xs, 1..3)).ts_count(), 2);
    (*::rustyswift_rt::Subscript::ts_at_mut(&mut xs, 0..2)).ts_sort();
    // nested: grid[i][j]
    let mut grid = vec![vec![1i64, 2], vec![3, 4]];
    assert_eq!(*::rustyswift_rt::Subscript::ts_at(&(*::rustyswift_rt::Subscript::ts_at(&grid, 1)), 0), 3);
    *::rustyswift_rt::Subscript::ts_at_mut(&mut (*::rustyswift_rt::Subscript::ts_at_mut(&mut grid, 1)), 0) = 9;
    assert_eq!(grid[1][0], 9);
    // fixed-size arrays
    let arr = [1i64, 2, 3];
    assert_eq!(*::rustyswift_rt::Subscript::ts_at(&arr, 2), 3);
}

#[test]
fn subscripts_through_borrowed_params() {
    fn read(xs: &Vec<i64>, i: i64) -> i64 {
        *::rustyswift_rt::Subscript::ts_at(&xs, i)
    }
    fn write(mut xs: &mut Vec<i64>, i: i64) {
        *::rustyswift_rt::Subscript::ts_at_mut(&mut xs, i) = 99;
        ::rustyswift_rt::SubscriptSet::ts_set(&mut xs, 0, 7);
    }
    let mut xs = vec![1i64, 2];
    assert_eq!(read(&xs, 1), 2);
    write(&mut xs, 1);
    assert_eq!(xs, vec![7, 99]);
}

#[test]
#[should_panic(expected = "Fatal error: Index out of range")]
fn subscript_negative_index() {
    let xs = vec![1i64];
    let _ = *::rustyswift_rt::Subscript::ts_at(&xs, -1);
}

#[test]
#[should_panic(expected = "Fatal error: Index out of range")]
fn subscript_past_end() {
    let xs = vec![1i64];
    let _ = *::rustyswift_rt::Subscript::ts_at(&xs, 1);
}

#[test]
#[should_panic(expected = "Range out of bounds")]
fn subscript_bad_range() {
    let xs = vec![1i64];
    let _ = ::rustyswift_rt::Subscript::ts_at(&xs, 0..2);
}

#[test]
fn value_subscripts() {
    let xs = strs(&["a", "b", "c"]);
    let s: String = ::rustyswift_rt::SubscriptGet::ts_get(&xs, 1);
    assert_eq!(s, "b");
    let sub: ::rustyswift_rt::ArraySlice<String> = ::rustyswift_rt::SubscriptGet::ts_get(&xs, 1..3);
    assert_eq!(sub, strs(&["b", "c"]));
    assert_eq!((sub.startIndex(), ::rustyswift_rt::SubscriptGet::ts_get(&sub, 2)), (1, "c".to_string()));
    let mut ys = vec![1i64, 2, 3, 4];
    ::rustyswift_rt::SubscriptSet::ts_set(&mut ys, 0, 100);
    ::rustyswift_rt::SubscriptSet::ts_set(&mut ys, 1..3, vec![7]);
    assert_eq!(ys, vec![100, 7, 4]);
    ::rustyswift_rt::SubscriptSet::ts_set(&mut ys, 0..=1, vec![]);
    assert_eq!(ys, vec![4]);
}

#[test]
fn dictionary_subscripts() {
    let mut d = sample_dict();
    // place: `d["a"]!`-style access
    assert_eq!(*::rustyswift_rt::Subscript::ts_at(&d, "a".to_string()), 1);
    *::rustyswift_rt::Subscript::ts_at_mut(&mut d, "a".to_string()) += 5;
    // Optional read: `d[k] ?? 0`, `if let v = d[k]`
    assert_eq!(::rustyswift_rt::SubscriptGet::ts_get(&d, "a".to_string()), Some(6));
    assert_eq!(::rustyswift_rt::SubscriptGet::ts_get(&d, "zz".to_string()).unwrap_or_else(|| 0), 0);
    // `d[k] = v` inserts, `d[k] = nil` removes
    ::rustyswift_rt::SubscriptSet::ts_set(&mut d, "c".to_string(), 3);
    assert_eq!(d["c"], 3);
    ::rustyswift_rt::SubscriptSet::ts_set(&mut d, "c".to_string(), None);
    assert!(!d.contains_key("c"));
    ::rustyswift_rt::SubscriptSet::ts_set(&mut d, "e".to_string(), Some(5));
    assert_eq!(d["e"], 5);
    // `d[k, default: 0] += 1`
    *::rustyswift_rt::SubscriptDefault::ts_at_default(&mut d, "n".to_string(), 0) += 1;
    *::rustyswift_rt::SubscriptDefault::ts_at_default(&mut d, "n".to_string(), 0) += 1;
    assert_eq!(::rustyswift_rt::SubscriptDefault::ts_get_default(&d, "n".to_string(), 0), 2);
    assert_eq!(::rustyswift_rt::SubscriptDefault::ts_get_default(&d, "q".to_string(), 0), 0);
    // integer keys with literal subscripts infer the key type
    let mut m: HashMap<i64, String> = HashMap::new();
    ::rustyswift_rt::SubscriptSet::ts_set(&mut m, 1, "one".to_string());
    assert_eq!(*::rustyswift_rt::Subscript::ts_at(&m, 1), "one");
    // word count via reduce(into:)
    let words = strs(&["a", "b", "a"]);
    let counts = words.reduce__into_(HashMap::new(), |__0, __1| {
        *::rustyswift_rt::SubscriptDefault::ts_at_default(&mut (*__0), __1, 0i64) += 1;
    });
    assert_eq!(counts["a"], 2);
}

#[test]
#[should_panic(expected = "Unexpectedly found nil")]
fn dictionary_missing_key_traps() {
    let d = sample_dict();
    let _ = *::rustyswift_rt::Subscript::ts_at(&d, "nope".to_string());
}

// ---------------------------------------------------------------- optionals / results

#[test]
fn optionals_and_results() {
    let o: Option<i64> = Some(2);
    assert_eq!(o.ts_map(|__0| __0 * 3), Some(6));
    assert_eq!(o.flatMap(|__0| if __0 > 1 { Some(__0) } else { None }), Some(2));
    assert_eq!(o.map(|__0| __0 + 1), Some(3)); // native API untouched
    assert_eq!(o.unwrap_or_else(|| 0), 2);
    let r: Result<i64, String> = Ok(1);
    assert_eq!(r.clone().ts_map(|__0| __0 + 1), Ok(2));
    assert_eq!(r.clone().flatMap(|__0| Ok::<i64, String>(__0 * 5)), Ok(5));
    let e: Result<i64, String> = Err("x".into());
    assert_eq!(e.mapError(|__0| __0.ts_count()), Err(1));
    fn thrower(r: Result<i64, String>) -> Result<i64, String> {
        Ok(r.get()? + 1)
    }
    assert_eq!(thrower(r), Ok(2));
}

// ---------------------------------------------------------------- numbers / free functions

#[test]
fn numbers() {
    let x: i64 = -7;
    assert!(10i64.isMultiple__of(5));
    assert!(!x.isMultiple__of(2));
    assert!(0i64.isMultiple__of(0));
    assert!(!3i64.isMultiple__of(0));
    assert_eq!(x.magnitude(), 7u64);
    assert_eq!(x.signum(), -1); // native, same as Swift
    assert_eq!(x.quotientAndRemainder__dividingBy(2), (-3, -1));
    assert_eq!(i64::ts_max(), i64::MAX);
    assert_eq!(i64::ts_min(), i64::MIN);
    assert_eq!(u8::ts_max(), 255);
    let d: f64 = 2.0;
    assert_eq!(16.0f64.squareRoot(), 4.0);
    assert_eq!(2.5f64.rounded(), 3.0);
    assert_eq!((-2.5f64).rounded(), -3.0);
    assert!(f64::nan().isNaN());
    assert!(f64::infinity().isInfinite());
    assert!(d.isFinite());
    assert!(0.0f64.isZero());
    assert_eq!((-1.5f64).magnitude(), 1.5);
    assert_eq!(7.5f64.truncatingRemainder__dividingBy(2.0), 1.5);
    assert!((f64::pi() - std::f64::consts::PI).abs() < 1e-12);
    assert_eq!(f64::greatestFiniteMagnitude(), f64::MAX);
}

#[test]
fn free_functions() {
    assert_eq!(abs(-3i64), 3);
    assert_eq!(abs(-2.5f64), 2.5);
    assert_eq!(min(3i64, 2), 2);
    assert_eq!(max(3i64, 2), 3);
    assert_eq!(min(1.5f64, -1.0), -1.0);
    assert_eq!(max(String::from("a"), String::from("b")), "b");
    assert_eq!(zip(vec![1i64, 2, 3], strs(&["a", "b"])), vec![(1, "a".to_string()), (2, "b".to_string())]);
    let xs = vec![1i64, 2];
    assert_eq!(zip(&xs, &xs).ts_count(), 2);
    assert_eq!(stride__from_to_by(0i64, 10, 3), vec![0, 3, 6, 9]);
    assert_eq!(stride__from_through_by(0i64, 9, 3), vec![0, 3, 6, 9]);
    assert_eq!(stride__from_to_by(5i64, 0, -2), vec![5, 3, 1]);
    assert_eq!(stride__from_through_by(0.0f64, 1.0, 0.5), vec![0.0, 0.5, 1.0]);
    assert_eq!(sqrt(9.0), 3.0);
    assert_eq!(pow(2.0, 10.0), 1024.0);
    assert_eq!(floor(1.7), 1.0);
    assert_eq!(ceil(1.2), 2.0);
    precondition(true, "fine");
    ts_precondition_1(true);
    assert(true, String::from("fine"));
    ts_assert_1(true);
}

#[test]
#[should_panic(expected = "Fatal error: boom")]
fn fatal_error() {
    fatalError(String::from("boom"));
}

#[test]
#[should_panic(expected = "Fatal error")]
fn fatal_error_0() {
    ts_fatalError_0();
}

#[test]
#[should_panic(expected = "Precondition failed: neg")]
fn precondition_fails() {
    precondition(false, "neg");
}

#[test]
fn read_line_signature() {
    // stdin is not interactive under the test harness; only check the type.
    let _f: fn() -> Option<String> = readLine;
}

// ---------------------------------------------------------------- description / print hook

#[derive(Debug)]
#[allow(dead_code)]
struct DebugOnly {
    x: i64,
}

struct Shown;
impl Display for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("shown!")
    }
}
impl std::fmt::Debug for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DEBUG")
    }
}

#[test]
fn describe_hook() {
    let s = String::from("hi");
    assert_eq!((&::rustyswift_rt::Describe(&s)).ts_describe(), "hi");
    assert_eq!((&Describe(&42i64)).ts_describe(), "42");
    assert_eq!((&Describe(&1.0f64)).ts_describe(), "1.0");
    assert_eq!((&Describe(&0.1f64)).ts_describe(), "0.1");
    assert_eq!((&Describe(&1e16f64)).ts_describe(), "1e+16");
    assert_eq!((&Describe(&1e-7f64)).ts_describe(), "1e-07");
    assert_eq!((&Describe(&f64::NAN)).ts_describe(), "nan");
    assert_eq!((&Describe(&true)).ts_describe(), "true");
    assert_eq!((&Describe(&'c')).ts_describe(), "c");
    assert_eq!((&Describe(&DebugOnly { x: 1 })).ts_describe(), "DebugOnly { x: 1 }");
    assert_eq!((&Describe(&Shown)).ts_describe(), "shown!"); // Display beats Debug
    assert_eq!((&Describe(&Some(3i64))).ts_describe(), "Optional(3)");
    assert_eq!((&Describe(&None::<i64>)).ts_describe(), "nil");
    assert_eq!((&Describe(&Some(String::from("a")))).ts_describe(), "Optional(\"a\")");
    assert_eq!((&Describe(&vec![1i64, 2])).ts_describe(), "[1, 2]");
    assert_eq!((&Describe(&strs(&["a", "b"]))).ts_describe(), "[\"a\", \"b\"]");
    assert_eq!((&Describe(&vec![1.0f64, 2.5])).ts_describe(), "[1.0, 2.5]");
    assert_eq!((&Describe(&(1i64, String::from("x")))).ts_describe(), "(1, \"x\")");
    assert_eq!((&Describe(&HashMap::<String, i64>::new())).ts_describe(), "[:]");
    let mut d = HashMap::new();
    d.insert(1i64, String::from("one"));
    assert_eq!((&Describe(&d)).ts_describe(), "[1: \"one\"]");
    assert_eq!((&Describe(&vec![DebugOnly { x: 2 }])).ts_describe(), "[DebugOnly { x: 2 }]");
    // a borrowed value
    let r = &s;
    assert_eq!((&Describe(&r)).ts_describe(), "hi");
    // `description` property
    assert_eq!(5i64.description(), "5");
    assert_eq!(vec![1i64].description(), "[1]");
}

fn generic_display<T: Display>(x: T) -> String {
    (&Describe(&x)).ts_describe()
}
fn generic_debug<T: std::fmt::Debug>(x: T) -> String {
    (&Describe(&x)).ts_describe()
}

#[test]
fn describe_in_generic_context() {
    assert_eq!(generic_display(Shown), "shown!");
    assert_eq!(generic_display(String::from("s")), "s");
    assert_eq!(generic_display(1.0f64), "1"); // only the Display bound is known here
    assert_eq!(generic_debug(Some(1i64)), "Some(1)");
}

// ---------------------------------------------------------------- no ambiguity

/// Every common Swift call on the core types, with only the prelude in scope.
/// This compiling at all is the test: an ambiguous name (two traits, or a trait
/// plus an inherent method with another signature) would be a compile error.
#[test]
fn prelude_brings_no_ambiguity() {
    let mut v: Vec<i64> = vec![1, 2, 3];
    let _ = (v.ts_count(), v.isEmpty(), v.ts_first(), v.ts_last(), v.ts_min(), v.ts_max());
    let _ = (v.ts_contains(1), v.ts_map(|__0| __0), v.ts_filter(|__0| __0 > 1), v.ts_reduce(0, |__0, __1| __0 + __1));
    let _ = (v.sorted(), v.reversed(), v.enumerated(), v.prefix(1), v.suffix(1), v.dropFirst(), v.dropLast());
    let _ = (v.firstIndex__of(1), v.first__where(|__0| __0 > 0), v.contains__where(|__0| __0 > 0), v.allSatisfy(|__0| __0 > 0));
    let _ = (v.description(), v.ts_capacity(), v.indices(), v.compactMap(|__0| Some(__0)), v.flatMap(|__0| vec![__0]));
    v.ts_append(4);
    v.append__contentsOf(vec![5]);
    v.insert___at(0, 0);
    let _ = (v.remove__at(0), v.removeLast(), v.removeFirst(), v.popLast());
    v.ts_sort();
    v.reverse();
    v.swapAt(0, 1);
    v.removeAll();

    let mut s = String::from("abc");
    let _ = (s.ts_count(), s.isEmpty(), s.ts_first(), s.ts_last(), s.ts_min(), s.ts_max());
    let _ = (s.ts_contains("a"), s.ts_map(|__0| __0), s.ts_filter(|__0| __0 != 'a'), s.ts_reduce(0, |__0, _| __0 + 1));
    let _ = (s.sorted(), s.reversed(), s.enumerated(), s.prefix(1), s.suffix(1), s.dropFirst(), s.dropLast());
    let _ = (s.uppercased(), s.lowercased(), s.hasPrefix("a"), s.hasSuffix("c"), s.description());
    let _ = (s.split__separator(" "), s.components__separatedBy(","), s.replacingOccurrences__of_with("a", "b"));
    s.ts_append("d");
    let _ = (s.removeLast(), s.popLast());

    let mut d: HashMap<String, i64> = HashMap::new();
    let _ = (d.ts_count(), d.isEmpty(), d.ts_keys(), d.ts_values(), d.ts_first(), d.description());
    let _ = (d.ts_map(|__0| __0.1), d.ts_filter(|__0| __0.1 > 0), d.ts_reduce(0, |__0, __1| __0 + __1.1));
    let _ = (d.sorted__by(|__0, __1| __0.0 < __1.0), d.max__by(|__0, __1| __0.1 < __1.1), d.mapValues(|__0| __0));
    let _ = d.updateValue___forKey(1, "k".to_string());
    let _ = d.removeValue__forKey("k".to_string());
    d.removeAll();

    let o: Option<i64> = Some(1);
    let _ = (o.ts_map(|__0| __0 + 1), o.flatMap(|__0| Some(__0)), o.map(|__0| __0), o.description(), o.is_some());

    let i: i64 = 4;
    let _ = (i.isMultiple__of(2), i.magnitude(), i.signum(), i.description(), i64::ts_max(), i.abs(), abs(i));
    let _ = (min(i, 3), max(i, 3), i.max(3), i.min(3)); // Ord::max/min still callable on numbers

    let f: f64 = 2.0;
    let _ = (f.squareRoot(), f.rounded(), f.isNaN(), f.magnitude(), f.description(), f64::pi(), abs(f));

    let c: char = 'a';
    let _ = (c.isNumber(), c.isLetter(), c.isWhitespace(), c.isUppercase(), c.isLowercase());
    let _ = (c.wholeNumberValue(), c.uppercased(), c.lowercased(), c.description());

    let r = 0i64..3;
    let _ = (r.ts_count(), r.isEmpty(), r.ts_map(|__0| __0), r.ts_filter(|__0| __0 > 0), r.ts_contains(1));
    let _ = (r.ts_min(), r.ts_max(), r.ts_first(), r.ts_last(), r.ts_reduce(0, |__0, __1| __0 + __1));
    let ri = 0i64..=3;
    let _ = (ri.ts_count(), ri.ts_map(|__0| __0), ri.sorted(), ri.reversed());
    // native Rust iterator use is unaffected
    let _: Vec<i64> = (0i64..3).map(|x| x * 2).collect();
    let _ = (0i64..3).count();
}
