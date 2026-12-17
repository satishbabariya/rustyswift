//! Swift string semantics: grapheme clusters (UAX #29), canonical equivalence
//! (UAX #15) and the `Character` type, tested through the runtime API the
//! compiler emits calls to.

#![allow(non_snake_case, clippy::needless_borrows_for_generic_args, clippy::op_ref, clippy::useless_vec, clippy::manual_hash_one)]
// the Foundation-style APIs are deprecated (#427) and still tested here
#![allow(deprecated)]

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, Hash, Hasher};

use rustyswift_rt::prelude::*;
use rustyswift_rt::unicode::{self, Graphemes};
use rustyswift_rt::{Character, Cmp, ForIn, StringKey};

#[path = "data/grapheme_break_test.rs"]
mod grapheme_break_test;
use grapheme_break_test::{TEST_DIFF, TEST_SAME};

fn ch(s: &str) -> Character {
    Character::new(s)
}

/// Every official case as (input, extended clusters).
fn official_cases() -> impl Iterator<Item = (&'static str, &'static [&'static str])> {
    TEST_SAME.iter().copied().chain(TEST_DIFF.iter().map(|&(s, ext, _legacy)| (s, ext)))
}

// ───────────────────────────────────────────── GraphemeBreakTest.txt

#[test]
fn grapheme_break_test_forward() {
    let mut n = 0;
    for (input, want) in official_cases() {
        let got: Vec<&str> = Graphemes::new(input).collect();
        assert_eq!(got, want, "forward segmentation of {input:?}");
        assert_eq!(unicode::grapheme_count(input), want.len(), "count of {input:?}");
        assert_eq!(input.to_string().ts_count(), want.len() as i64, "ts_count of {input:?}");
        n += 1;
    }
    assert_eq!(n, TEST_SAME.len() + TEST_DIFF.len());
    assert!(n > 800, "only {n} official cases");
}

#[test]
fn grapheme_break_test_backward() {
    for (input, want) in official_cases() {
        let mut got: Vec<&str> = Graphemes::new(input).rev().collect();
        got.reverse();
        assert_eq!(got, want, "backward segmentation of {input:?}");
    }
}

#[test]
fn grapheme_break_test_mixed_directions() {
    // Alternate next()/next_back(): both ends must agree on every boundary.
    for (input, want) in official_cases() {
        let mut g = Graphemes::new(input);
        let (mut front, mut back) = (Vec::new(), Vec::new());
        let mut toggle = false;
        loop {
            let x = if toggle { g.next_back().map(|x| (true, x)) } else { g.next().map(|x| (false, x)) };
            match x {
                Some((true, x)) => back.push(x),
                Some((false, x)) => front.push(x),
                None => break,
            }
            toggle = !toggle;
        }
        back.reverse();
        front.extend(back);
        assert_eq!(front, want, "mixed segmentation of {input:?}");
    }
}

#[test]
fn grapheme_break_test_in_context() {
    // The same cases embedded in ASCII text, and every case concatenated
    // after a different one: boundaries at the joints follow the rules too,
    // and restarting from any boundary gives the same answer.
    for (input, want) in official_cases() {
        let s = format!("ab{input}yz");
        let got: Vec<&str> = Graphemes::new(&s).collect();
        let mut expect = vec!["a", "b"];
        // A leading Extend/ZWJ/SpacingMark attaches to "b"; a trailing Prepend
        // takes "y": compare only the clean cases.
        if got.len() == want.len() + 4 {
            expect.extend_from_slice(want);
            expect.extend(["y", "z"]);
            assert_eq!(got, expect, "{s:?}");
        }
        let mut back: Vec<&str> = Graphemes::new(&s).rev().collect();
        back.reverse();
        assert_eq!(back, got, "backward in context {s:?}");
        // Restart from every forward boundary.
        let mut at = 0;
        for g in &got {
            assert_eq!(unicode::next_boundary(&s, at), at + g.len(), "restart in {s:?} at {at}");
            assert_eq!(unicode::prev_boundary(&s, 0, at + g.len()), at, "prev boundary in {s:?}");
            at += g.len();
        }
    }
}

#[test]
fn extra_grapheme_cases() {
    let cases: &[(&str, &[&str])] = &[
        ("\u{1F468}\u{200D}\u{1F467}\u{200D}\u{1F466}", &["\u{1F468}\u{200D}\u{1F467}\u{200D}\u{1F466}"]),
        ("\u{1F938}\u{1F3FE}\u{1F3FE}", &["\u{1F938}\u{1F3FE}\u{1F3FE}"]),
        ("\u{06DD}\r", &["\u{06DD}", "\r"]),
        ("\u{20}\u{600}\u{600}\u{20}", &["\u{20}", "\u{600}\u{600}\u{20}"]),
        ("\u{600}\u{20}\u{20}", &["\u{600}\u{20}", "\u{20}"]),
        ("\u{94D}\u{93C}\u{915}", &["\u{94D}\u{93C}\u{915}"]),
        // flags pair up left to right
        ("🇨🇭🇩🇪🇫", &["🇨🇭", "🇩🇪", "🇫"]),
        ("a\r\nb", &["a", "\r\n", "b"]),
        ("\r\r\n\n", &["\r", "\r\n", "\n"]),
        // Hangul syllable from jamo
        ("\u{1100}\u{1161}\u{11A8}\u{1100}", &["\u{1100}\u{1161}\u{11A8}", "\u{1100}"]),
        // Devanagari conjunct क्षि
        ("\u{915}\u{94D}\u{937}\u{93F}", &["\u{915}\u{94D}\u{937}\u{93F}"]),
        // keycap, skin tone, ZWJ profession, rainbow flag
        ("1\u{FE0F}\u{20E3}👍🏽👩‍💻🏳️‍🌈", &["1\u{FE0F}\u{20E3}", "👍🏽", "👩‍💻", "🏳️‍🌈"]),
    ];
    for (input, want) in cases {
        let got: Vec<&str> = Graphemes::new(input).collect();
        assert_eq!(&got, want, "{input:?}");
        let mut back: Vec<&str> = Graphemes::new(input).rev().collect();
        back.reverse();
        assert_eq!(&back, want, "backward {input:?}");
    }
}

// ───────────────────────────────────────────── count and the issue's examples

#[test]
fn count_is_grapheme_clusters() {
    assert_eq!("🇨🇭".to_string().ts_count(), 1);
    assert_eq!("e\u{301}".to_string().ts_count(), 1);
    assert_eq!("👨‍👩‍👧".to_string().ts_count(), 1);
    assert_eq!("👨‍👩‍👧‍👦".to_string().ts_count(), 1);
    assert_eq!("café".to_string().ts_count(), 4);
    assert_eq!("cafe\u{301}".to_string().ts_count(), 4);
    assert_eq!("Hello, café! 🇨🇭".to_string().ts_count(), 14);
    assert_eq!("a\r\nb".to_string().ts_count(), 3);
    assert_eq!("".to_string().ts_count(), 0);
    let r: &str = "🇨🇭🇩🇪";
    assert_eq!(r.ts_count(), 2);
    assert!(!"🇨🇭".to_string().isEmpty());
    // the escape hatches count scalars and bytes
    assert_eq!("🇨🇭".to_string().unicodeScalars().ts_count(), 2);
    assert_eq!("🇨🇭".to_string().utf8().ts_count(), 8);
    assert_eq!("🇨🇭".to_string().utf16().ts_count(), 4);
}

#[test]
fn ascii_fast_paths_agree() {
    let samples = ["", "a", "ab", "\r\n", "a\r\nb\r\r\n", "\n\r", "x\u{301}", "a\u{200D}b", "ab\u{308}"];
    for s in samples {
        let slow: Vec<&str> = Graphemes::new(s).collect();
        assert_eq!(unicode::grapheme_count(s), slow.len(), "{s:?}");
    }
}

// ───────────────────────────────────────────── canonical equivalence

#[test]
fn canonical_equality() {
    let nfc = String::from("caf\u{E9}");
    let nfd = String::from("cafe\u{301}");
    assert_ne!(nfc, nfd, "Rust's own == compares bytes");
    assert!(Cmp(&nfc, &nfd).ts_eq());
    assert!(!Cmp(&nfc, &nfd).ts_ne());
    assert!(rustyswift_rt::ts_eq(&nfc, &nfd));
    assert!(rustyswift_rt::ts_eq("\u{212B}", "\u{C5}"), "ANGSTROM SIGN ≡ Å");
    assert!(rustyswift_rt::ts_eq("A\u{30A}", "\u{212B}"));
    assert!(rustyswift_rt::ts_eq("\u{1E0A}\u{323}", "\u{1E0C}\u{307}"), "reordering");
    assert!(rustyswift_rt::ts_eq("\u{1100}\u{1161}\u{11A8}", "\u{AC01}"), "Hangul");
    assert!(!rustyswift_rt::ts_eq("e", "e\u{301}"));
    assert!(!rustyswift_rt::ts_eq("\u{1E9B}\u{323}", "\u{1E69}"), "compatibility is not canonical");
    assert!(!rustyswift_rt::ts_eq("ﬁ", "fi"));
}

#[test]
fn canonical_ordering() {
    use std::cmp::Ordering::*;
    // NFC scalar order: "é" (U+E9) sorts after "z", in both spellings
    assert_eq!(rustyswift_rt::ts_cmp("cafe\u{301}", "cafz"), Greater);
    assert_eq!(rustyswift_rt::ts_cmp("caf\u{E9}", "cafz"), Greater);
    assert_eq!(rustyswift_rt::ts_cmp("caf\u{E9}", "cafe\u{301}"), Equal);
    assert!(Cmp(&String::from("abc"), &String::from("abd")).ts_lt());
    assert!(Cmp(&String::from("abc"), &String::from("abc")).ts_le());
    assert!(Cmp(&String::from("b"), &String::from("abc")).ts_gt());
    assert!(Cmp(&String::from("e\u{301}"), &String::from("\u{E9}")).ts_ge());
    assert!(!Cmp(&String::from("e\u{301}"), &String::from("\u{E9}")).ts_lt());
    // byte order would put the decomposed form first
    assert!("cafe\u{301}" < "cafz");
}

#[test]
fn cmp_dispatch_covers_text_and_falls_back() {
    // text: canonical
    let s = String::from("e\u{301}");
    let r: &str = "\u{E9}";
    assert!(Cmp(&s, &r).ts_eq());
    assert!(Cmp(&r, &s).ts_eq());
    assert!(Cmp(&&s, &String::from("\u{E9}")).ts_eq(), "borrowed operand");
    assert!(Cmp(&ch("e\u{301}"), &'\u{E9}').ts_eq());
    assert!(Cmp(&'\u{E9}', &ch("e\u{301}")).ts_eq());
    assert!(Cmp(&ch("a"), &String::from("a")).ts_eq(), "Character == String literal");
    assert!(Cmp(&'a', &'b').ts_lt());
    assert!(Cmp(&Some(s.clone()), &Some(String::from("\u{E9}"))).ts_eq());
    assert!(Cmp(&None::<String>, &None::<String>).ts_eq());
    assert!(Cmp(&Some(s.clone()), &None::<String>).ts_ne());
    assert!(Cmp(&vec![s.clone()], &vec![String::from("\u{E9}")]).ts_eq());
    assert!(Cmp(&vec![s.clone()], &vec![String::from("\u{E9}"), s.clone()]).ts_ne());
    // everything else: PartialEq / PartialOrd
    let x: i64 = 3;
    assert!(Cmp(&x, &3).ts_eq());
    assert!(Cmp(&1, &x).ts_lt());
    assert!(Cmp(&2.5, &1.0).ts_gt());
    assert!(Cmp(&vec![1, 2], &vec![1, 2]).ts_eq());
    assert!(Cmp(&(1, "a"), &(1, "a")).ts_eq());
    assert!(Cmp(&Some(1), &Some(2)).ts_ne());
    #[derive(PartialEq, PartialOrd)]
    struct P(i64);
    assert!(Cmp(&P(1), &P(2)).ts_le());
    assert!(Cmp(&f64::NAN, &f64::NAN).ts_ne());
    assert!(Cmp(&1, &1).ts_eq(), "two untyped integer literals");
    assert!(Cmp(&Some(1i64), &Some(1i64)).ts_eq());
    assert!(Cmp(&"a", &"b").ts_lt(), "&str literals are text");
    let xs: Vec<i64> = vec![1, 2, 2];
    assert_eq!(xs.ts_filter(|x| Cmp(&x, &2).ts_eq()).ts_count(), 2);
    // inside a closure over string elements
    let words = vec![String::from("caf\u{E9}"), String::from("tea")];
    assert_eq!(words.ts_filter(|w| Cmp(&w, &String::from("cafe\u{301}")).ts_eq()).ts_count(), 1);
}

#[test]
fn hashing_is_canonical() {
    let st = std::collections::hash_map::RandomState::new();
    let h = |s: &str| {
        let mut hs = st.build_hasher();
        rustyswift_rt::ts_hash(s, &mut hs);
        hs.finish()
    };
    assert_eq!(h("caf\u{E9}"), h("cafe\u{301}"));
    assert_ne!(h("cafe"), h("caf\u{E9}"));
    // Character and StringKey hash canonically, so they work as keys
    let set: HashSet<Character> = [ch("\u{E9}"), ch("e\u{301}"), ch("e")].into_iter().collect();
    assert_eq!(set.len(), 2);
    let mut d: HashMap<StringKey, i64> = HashMap::new();
    d.insert(StringKey::from("caf\u{E9}"), 1);
    *d.entry(StringKey::from("cafe\u{301}")).or_insert(0) += 1;
    assert_eq!(d.len(), 1);
    assert_eq!(d[&StringKey::from("caf\u{E9}")], 2);
    // the key keeps its original spelling
    assert_eq!(d.keys().next().unwrap().as_str(), "caf\u{E9}");
    assert!(StringKey::from("b") < StringKey::from("a\u{301}"), "NFC: á is U+E1");
    // plain String keys stay byte-exact (documented divergence)
    let mut plain: HashMap<String, i64> = HashMap::new();
    plain.insert("caf\u{E9}".into(), 1);
    plain.insert("cafe\u{301}".into(), 2);
    assert_eq!(plain.len(), 2);
}

#[test]
fn normalization_forms() {
    let cases = [
        // (source, NFD, NFC)
        ("\u{1E0A}\u{323}", "D\u{323}\u{307}", "\u{1E0C}\u{307}"),
        ("\u{1E0C}\u{307}", "D\u{323}\u{307}", "\u{1E0C}\u{307}"),
        ("D\u{307}\u{323}", "D\u{323}\u{307}", "\u{1E0C}\u{307}"),
        ("\u{212B}", "A\u{30A}", "\u{C5}"),
        ("\u{2126}", "\u{3A9}", "\u{3A9}"),
        ("\u{1E9B}\u{323}", "\u{17F}\u{323}\u{307}", "\u{1E9B}\u{323}"),
        ("\u{AC01}", "\u{1100}\u{1161}\u{11A8}", "\u{AC01}"),
        ("\u{0B47}\u{0B3E}", "\u{0B47}\u{0B3E}", "\u{0B4B}"),
        ("\u{0958}", "\u{0915}\u{093C}", "\u{0915}\u{093C}"),
        ("\u{2ADC}", "\u{2ADD}\u{338}", "\u{2ADD}\u{338}"),
        ("e\u{301}\u{301}", "e\u{301}\u{301}", "\u{E9}\u{301}"),
        ("a\u{323}\u{302}", "a\u{323}\u{302}", "\u{1EAD}"),
        ("\u{1EAD}", "a\u{323}\u{302}", "\u{1EAD}"),
        ("\u{11099}\u{110BA}", "\u{11099}\u{110BA}", "\u{1109A}"),
        ("ascii only", "ascii only", "ascii only"),
    ];
    for (src, d, c) in cases {
        let s = src.to_string();
        assert_eq!(s.decomposedStringWithCanonicalMapping(), d, "NFD {src:?}");
        assert_eq!(s.precomposedStringWithCanonicalMapping(), c, "NFC {src:?}");
        assert!(rustyswift_rt::ts_eq(src, d) && rustyswift_rt::ts_eq(src, c));
    }
}

#[test]
fn normalization_invariants_for_every_scalar() {
    // For each scalar: NFC and NFD are canonically equivalent to it, stable
    // under re-normalization, and agree with each other.
    let mut decomposable = 0;
    for u in 0..=0x10FFFFu32 {
        let Some(c) = char::from_u32(u) else { continue };
        let mut buf = [0; 4];
        let s: &str = c.encode_utf8(&mut buf);
        let d = unicode::nfd(s);
        let n = unicode::nfc(s);
        if d != s {
            decomposable += 1;
        }
        assert_eq!(unicode::nfd(&n), d, "NFD(NFC) U+{u:04X}");
        assert_eq!(unicode::nfc(&d), n, "NFC(NFD) U+{u:04X}");
        assert_eq!(unicode::nfc(&n), n, "NFC idempotent U+{u:04X}");
        assert!(unicode::is_nfc_quick(&n) || unicode::nfc(&n) == n);
        // NFD is canonically ordered
        let classes: Vec<u8> = d.chars().map(unicode::combining_class).collect();
        for w in classes.windows(2) {
            assert!(w[1] == 0 || w[0] <= w[1], "order of NFD U+{u:04X}");
        }
    }
    // Unicode has 2,000-odd canonically decomposable scalars (11,172 Hangul syllables too)
    assert!(decomposable > 13_000, "{decomposable}");
}

// ───────────────────────────────────────────── Character

#[test]
fn character_type() {
    assert_eq!(std::mem::size_of::<Character>(), 24);
    let a = ch("e\u{301}");
    let b = a; // Copy
    assert_eq!(a, b);
    assert_eq!(a, ch("\u{E9}"));
    assert_eq!(a, '\u{E9}');
    assert_eq!('\u{E9}', a);
    assert_eq!(a, "\u{E9}");
    assert_eq!(a.as_str(), "e\u{301}", "the original scalars are kept");
    assert_eq!(a.unicodeScalars(), vec!['e', '\u{301}']);
    assert_eq!(a.utf8().ts_count(), 3);
    assert!(ch("a") < ch("b"));
    assert!(ch("z") < ch("e\u{301}"), "NFC order: é is U+E9");
    const X: Character = Character::from_char('x');
    assert_eq!(X, 'x');
    assert_eq!(Character::from('🇨'), '🇨');
    assert_eq!(Character::try_new("ab"), None);
    assert_eq!(Character::try_new(""), None);
    assert_eq!(Character::try_new("🇨🇭").map(|c| c.to_string()), Some("🇨🇭".to_string()));
    // long clusters are interned and still compare and print
    let family = "👨‍👩‍👧‍👦";
    assert!(family.len() > Character::INLINE_CAPACITY);
    let f1 = ch(family);
    let f2 = Character::from(String::from(family));
    assert_eq!(f1, f2);
    assert_eq!(f1.as_str(), family);
    assert_eq!(format!("[{f1}]"), format!("[{family}]"));
    assert_eq!(format!("{:?}", ch("a")), "\"a\"");
    let joined: String = [ch("a"), ch("🇨🇭"), f1].into_iter().collect();
    assert_eq!(joined, format!("a🇨🇭{family}"));
    let mut s = String::new();
    s.extend([ch("x"), ch("y")]);
    assert_eq!(s, "xy");
    assert_eq!(String::from(ch("é")), "é");
    // `Character::from(e)` accepts everything a Character-typed slot may receive
    let slot = |c: Character| c;
    assert_eq!(slot(Character::from('a')), "a");
    assert_eq!(slot(Character::from("🇨🇭")), "🇨🇭");
    assert_eq!(slot(Character::from(String::from("e\u{301}"))), '\u{E9}');
    assert_eq!(slot(Character::from(ch("x"))), 'x');
    assert_eq!(slot(Character::from(&ch("x"))), 'x');
}

#[test]
#[should_panic(expected = "more than one extended grapheme cluster")]
fn character_from_two_clusters_traps() {
    let _ = Character::new("ab");
}

#[test]
#[should_panic(expected = "empty String")]
fn character_from_empty_traps() {
    let _ = Character::from("");
}

#[test]
fn character_properties() {
    assert!(ch("e\u{301}").isLetter());
    assert!(ch("7").isNumber());
    assert_eq!(ch("7").wholeNumberValue(), Some(7));
    assert_eq!(ch("7\u{20E3}").wholeNumberValue(), None);
    assert_eq!(ch("\r\n").asciiValue(), Some(10));
    assert!(ch("\r\n").isASCII());
    assert!(ch("\r\n").isNewline());
    assert!(!ch("e\u{301}").isASCII());
    assert_eq!(ch("A").asciiValue(), Some(65));
    assert!(ch("E\u{301}").isUppercase());
    assert!(!ch("E\u{301}").isLowercase());
    assert!(ch("e\u{301}").isLowercase());
    assert!(!ch("🇨🇭").isUppercase() && !ch("🇨🇭").isLowercase());
    assert_eq!(ch("e\u{301}").uppercased(), "E\u{301}");
    assert_eq!(ch("ß").uppercased(), "SS");
    assert_eq!(ch("f").hexDigitValue(), Some(15));
    assert!(ch(" ").isWhitespace());
    assert!(ch("!").isPunctuation());
    // the `char` impls are unchanged
    assert!('7'.isNumber());
    assert_eq!('A'.asciiValue(), Some(65));
}

#[test]
fn character_description() {
    assert_eq!(ch("🇨🇭").description(), "🇨🇭");
    assert_eq!(vec![ch("a"), ch("e\u{301}")].description(), "[\"a\", \"e\u{301}\"]");
    assert_eq!((&rustyswift_rt::Describe(&ch("x"))).ts_describe(), "x");
}

// ───────────────────────────────────────────── String API in Characters

#[test]
fn first_last_and_iteration() {
    let s = String::from("🇨🇭e\u{301}x👨‍👩‍👧");
    assert_eq!(s.ts_first(), Some(ch("🇨🇭")));
    assert_eq!(s.ts_last(), Some(ch("👨‍👩‍👧")));
    assert_eq!(String::new().ts_first(), None);
    assert_eq!(String::new().ts_last(), None);
    let all: Vec<String> = s.ts_map(|c| c.to_string());
    assert_eq!(all, vec!["🇨🇭", "e\u{301}", "x", "👨‍👩‍👧"]);
    assert_eq!(s.enumerated()[1], (1, ch("\u{E9}")));
    assert_eq!(s.firstIndex__of('\u{E9}'), Some(1));
    assert_eq!(s.firstIndex__of(ch("x")), Some(2));
    assert_eq!(s.firstIndex__of('e'), None, "an e with an accent is not an e");
    assert_eq!("abab".to_string().lastIndex__of('b'), Some(3));
    let mut seen = Vec::new();
    s.forEach(|c| seen.push(c.unicodeScalars().len()));
    assert_eq!(seen, vec![2, 2, 1, 5]);
    assert_eq!(s.ts_filter(|c| !c.isASCII()), "🇨🇭e\u{301}👨‍👩‍👧");
    assert_eq!(s.count__where(|c| c == 'x'), 1);
    assert!(s.contains__where(|c| c == "\u{E9}"));
    assert_eq!(s.ts_reduce(0i64, |n, c| n + c.unicodeScalars().len() as i64), 10);
    let sorted = "cab".to_string().sorted();
    assert_eq!(sorted, vec!['a', 'b', 'c']);
    assert_eq!("ba".to_string().ts_min(), Some(ch("a")));
    assert_eq!("e\u{301}z".to_string().ts_max(), Some(ch("é")), "NFC order");
}

#[test]
fn for_in_lowering_iterates_characters() {
    let s = String::from("a🇨🇭e\u{301}");
    let mut got = Vec::new();
    for c in ForIn::new(&s).ts_iter() {
        got.push(c);
    }
    assert_eq!(got, vec![ch("a"), ch("🇨🇭"), ch("é")]);
    let r: &str = "xy";
    assert_eq!(ForIn::new(r).ts_iter().count(), 2);
    let owned: Vec<Character> = ForIn::new(s.clone()).ts_iter().collect();
    assert_eq!(owned.len(), 3);
    let back: Vec<Character> = ForIn::new(s.clone()).ts_iter().rev().collect();
    assert_eq!(back, vec![ch("é"), ch("🇨🇭"), ch("a")]);
    // anything else keeps IntoIterator
    let v = vec![1i64, 2, 3];
    let mut sum = 0;
    for x in ForIn::new(&v).ts_iter() {
        sum += x;
    }
    for x in ForIn::new(v).ts_iter() {
        sum += x;
    }
    for x in ForIn::new(0..3i64).ts_iter() {
        sum += x;
    }
    assert_eq!(sum, 15);
    let mut d = HashMap::new();
    d.insert(1i64, 2i64);
    for (k, v) in ForIn::new(&d).ts_iter() {
        assert_eq!((*k, *v), (1, 2));
    }
}

#[test]
fn slicing_by_characters() {
    let s = String::from("🇨🇭🇩🇪e\u{301}!");
    assert_eq!(s.reversed(), "!e\u{301}🇩🇪🇨🇭");
    assert_eq!("Hello, café! 🇨🇭".to_string().reversed(), "🇨🇭 !éfac ,olleH");
    assert_eq!(s.prefix(1), "🇨🇭");
    assert_eq!(s.prefix(3), "🇨🇭🇩🇪e\u{301}");
    assert_eq!(s.prefix(99), s);
    assert_eq!(s.prefix(0), "");
    assert_eq!(s.suffix(2), "e\u{301}!");
    assert_eq!(s.suffix(99), s);
    assert_eq!(s.suffix(0), "");
    assert_eq!(s.dropFirst(), "🇩🇪e\u{301}!");
    assert_eq!(s.dropLast(), "🇨🇭🇩🇪e\u{301}");
    assert_eq!(s.ts_dropFirst_1(2), "e\u{301}!");
    assert_eq!(s.ts_dropLast_1(2), "🇨🇭🇩🇪");
    assert_eq!(s.ts_dropLast_1(9), "");
    assert_eq!(s.ts_dropFirst_1(9), "");
    assert_eq!("abc\r\n".to_string().dropLast(), "abc");
    assert_eq!("abc\r\n".to_string().suffix(1), "\r\n");
    assert_eq!("ab".to_string().suffix(1), "b");
}

#[test]
#[should_panic(expected = "negative number")]
fn prefix_negative_traps() {
    let _ = "abc".to_string().prefix(-1);
}

#[test]
fn mutation_by_characters() {
    let mut s = String::from("a🇨🇭e\u{301}");
    assert_eq!(s.removeLast(), ch("é"));
    assert_eq!(s, "a🇨🇭");
    assert_eq!(s.popLast(), Some(ch("🇨🇭")));
    s.ts_append(ch("👍🏽"));
    s.ts_append('!');
    assert_eq!(s.removeFirst(), 'a');
    assert_eq!(s, "👍🏽!");
    assert_eq!(s.removeFirst(), ch("👍🏽"));
    assert_eq!(s.popLast(), Some(ch("!")));
    assert_eq!(s.popLast(), None);
    let mut t = String::from("x\r\n");
    assert_eq!(t.removeLast(), "\r\n");
    assert_eq!(t, "x");
}

#[test]
#[should_panic(expected = "Can't remove last element from an empty collection")]
fn remove_last_empty_traps() {
    String::new().removeLast();
}

#[test]
fn searching_matches_whole_clusters() {
    let s = String::from("cafe\u{301} au lait");
    assert!(s.ts_contains("caf\u{E9}"), "canonically equivalent substring");
    assert!(s.ts_contains('\u{E9}'));
    assert!(!s.ts_contains("cafe "), "e is followed by an accent");
    assert!(!s.ts_contains('e') || s.ts_contains("lait"), "sanity");
    assert!(!String::from("e\u{301}").ts_contains('e'));
    assert!(s.ts_contains(""));
    assert!(s.hasPrefix("caf\u{E9}"));
    assert!(!s.hasPrefix("cafe"));
    assert!(s.hasPrefix(""));
    assert!(s.starts__with(ch("c")));
    assert!(String::from("na\u{EF}ve").hasSuffix("i\u{308}ve"));
    assert!(!String::from("e\u{301}").hasSuffix("\u{301}"));
    assert!(!String::from("🇨🇭🇩🇪").ts_contains("🇭🇩"), "no match across flag pairs");
    assert!(String::from("🇨🇭🇩🇪").ts_contains("🇩🇪"));
    assert!(!String::from("a\r\nb").ts_contains("\r"));
    assert!(String::from("a\r\nb").ts_contains("\r\n"));
    // the fast path still works for plain text
    assert!(String::from("Hello, World").ts_contains("lo, W"));
    assert!(String::from("Hello, World").hasSuffix("World"));
}

#[test]
fn splitting_and_replacing() {
    let s = String::from("e\u{301},cafe\u{301},,x");
    assert_eq!(s.split__separator(','), vec!["e\u{301}", "cafe\u{301}", "x"]);
    assert_eq!(s.components__separatedBy(","), vec!["e\u{301}", "cafe\u{301}", "", "x"]);
    assert_eq!(s.split__separator('\u{E9}'), vec![",caf", ",,x"]);
    assert_eq!(
        String::from("e\u{301}e").replacingOccurrences__of_with('e', "E"),
        "e\u{301}E",
        "only the bare e is replaced"
    );
    assert_eq!(String::from("caf\u{E9}!").replacingOccurrences__of_with("e\u{301}", "e"), "cafe!");
    assert_eq!(String::from("aaa").replacingOccurrences__of_with("", "x"), "aaa");
    assert_eq!(String::from("🇨🇭|🇩🇪").split__separator("|"), vec!["🇨🇭", "🇩🇪"]);
    assert_eq!(String::from("a  b").split__separator(' '), vec!["a", "b"]);
    assert_eq!(String::from("").components__separatedBy(","), vec![""]);
    assert_eq!(vec![ch("a"), ch("🇨🇭")].joined__separator("-"), "a-🇨🇭");
    assert_eq!(String::init__repeating_count(ch("🇨🇭"), 2), "🇨🇭🇨🇭");
}

// ───────────────────────────────────────────── pattern matching

#[test]
fn switch_patterns() {
    use rustyswift_rt::ts_matches;
    let c = ch("e\u{301}");
    assert!(ts_matches(&'\u{E9}', &c));
    assert!(ts_matches(&"\u{E9}", &c));
    assert!(!ts_matches(&'e', &c));
    assert!(ts_matches(&('a'..='z'), &ch("q")));
    assert!(!ts_matches(&('a'..='z'), &c), "é sorts after z");
    assert!(ts_matches(&('0'..='9'), &ch("7")));
    assert!(ts_matches(&('a'..'c'), &'b'));
    assert!(!ts_matches(&('a'..'c'), &'c'));
    // Swift Character ranges compare clusters: q + accent (no precomposed
    // form) sorts between a and z
    assert!(ts_matches(&('a'..='z'), &ch("q\u{301}")));
    // string switch
    assert!(ts_matches(&"caf\u{E9}", &String::from("cafe\u{301}")));
    assert!(ts_matches(&String::from("x"), &"x"));
}

// ───────────────────────────────────────────── Unicode version

#[test]
fn unicode_version() {
    assert_eq!(unicode::UNICODE_VERSION, (18, 0, 0));
}

// Make sure `Hash` and `Eq` agree for Character over a few tricky pairs.
#[test]
fn character_hash_eq_consistency() {
    let st = std::collections::hash_map::RandomState::new();
    let h = |c: &Character| {
        let mut hs = st.build_hasher();
        c.hash(&mut hs);
        hs.finish()
    };
    let pairs = [("\u{E9}", "e\u{301}"), ("\u{212B}", "A\u{30A}"), ("\u{AC01}", "\u{1100}\u{1161}\u{11A8}"), ("\u{1E0A}\u{323}", "D\u{323}\u{307}")];
    for (a, b) in pairs {
        let (a, b) = (ch(a), ch(b));
        assert_eq!(a, b);
        assert_eq!(h(&a), h(&b));
        assert_eq!(a.cmp(&b), std::cmp::Ordering::Equal);
    }
}

// #134: `firstRange(of:)`, `ranges(of:)`, `replacing(_:with:)`, `replaceSubrange`,
// `replace(_:with:)`, `String(decoding:as:)` and range bounds.
#[test]
fn string_ranges_and_replacing() {
    let s = String::from("Hello, wörld 👋🏼!");
    let r = s.firstRange__of("wörld").unwrap();
    assert_eq!((r.lowerBound(), r.upperBound()), (7, 12));
    assert_eq!(s.ts_get(r), "wörld");
    assert_eq!(s.firstRange__of("👋🏼").unwrap(), 13..14);
    assert_eq!(s.firstRange__of("zz"), None);
    assert_eq!(s.firstRange__of(""), Some(0..0));
    // canonical equivalence: a decomposed needle matches the precomposed text
    assert_eq!(s.firstRange__of("wo\u{308}rld"), Some(7..12));
    // whole clusters: `e` does not match the `e` of `e\u{301}`
    assert_eq!("cafe\u{301} e".firstRange__of("e"), Some(5..6));
    assert_eq!("abcabc".ranges__of("bc"), vec![1..3, 4..6]);

    assert_eq!("banana".replacing___with("an", "AN"), "bANANa");
    assert_eq!("a-b-c".replacing___with('-', "+"), "a+b+c");
    assert_eq!("aaaa".replacing___with_maxReplacements("a", "b", 2), "bbaa");
    let mut t = String::from("a-b-c");
    t.replace___with("-", "");
    assert_eq!(t, "abc");

    let mut u = String::from("Hello, wörld");
    u.replaceSubrange___with(5..=5, ';');
    assert_eq!(u, "Hello; wörld");
    u.replaceSubrange___with(7..12, "🇨🇭");
    assert_eq!(u, "Hello; 🇨🇭");
    u.replaceSubrange___with(0..0, ">> ");
    assert_eq!(u, ">> Hello; 🇨🇭");
    u.replaceSubrange___with(3.., "");
    assert_eq!(u, ">> ");

    assert_eq!(String::init__decoding_as(vec![0x48, 0x69, 0xE2, 0x9C, 0x93], UTF8), "Hi✓");
    assert_eq!(String::init__decoding_as(vec![0x61, 0xFF, 0x62], UTF8), "a\u{FFFD}b");
    assert_eq!(String::init__decoding_as(vec![0xD83D, 0xDE00], UTF16), "😀");
    assert_eq!(String::init__decoding_as(vec![0x41, 0xD800], UTF32), "A\u{FFFD}");
}

#[test]
#[should_panic(expected = "out of bounds")]
fn replace_subrange_out_of_bounds() {
    let mut s = String::from("ab");
    s.replaceSubrange___with(1..5, "x");
}
