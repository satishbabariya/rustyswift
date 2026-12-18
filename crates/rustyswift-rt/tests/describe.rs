//! Swift default descriptions for user types (#17) and the `String(x)` hook (#19).
//! The impls below are exactly what the lowering emits (see docs/DESIGN.md,
//! "Printing user types").

#![allow(clippy::useless_vec, clippy::borrow_deref_ref, clippy::needless_borrows_for_generic_args, clippy::just_underscores_and_digits, clippy::redundant_closure, clippy::unnecessary_literal_unwrap, non_snake_case, non_camel_case_types, dead_code, clippy::needless_borrow)]

use rustyswift_rt::prelude::*;

fn describe<T: rustyswift_rt::SwiftDescription + ?Sized>(x: &T) -> String {
    (&::rustyswift_rt::Describe(x)).ts_describe()
}

// struct Point { var x: Int; var y: Int }
#[derive(Debug, Clone)]
struct Point {
    x: i64,
    y: i64,
}
impl ::rustyswift_rt::SwiftDescription for Point {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) {
        n.name("Point");
    }
    fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) {
        m.ts_struct::<Self>();
        m.field("x", &self.x);
        m.field("y", &self.y);
    }
}

// struct Person { let name: String; var age: Int; var nickname: String? = nil }
#[derive(Debug, Clone)]
struct Person {
    name: String,
    age: i64,
    nickname: Option<String>,
}
impl ::rustyswift_rt::SwiftDescription for Person {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) {
        n.name("Person");
    }
    fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) {
        m.ts_struct::<Self>();
        m.field("name", &self.name);
        m.field("age", &self.age);
        m.field("nickname", &self.nickname);
    }
}

// struct Rect { var origin: Point; var size: Int }
#[derive(Debug, Clone)]
struct Rect {
    origin: Point,
    size: i64,
}
impl ::rustyswift_rt::SwiftDescription for Rect {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) {
        n.name("Rect");
    }
    fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) {
        m.ts_struct::<Self>();
        m.field("origin", &self.origin);
        m.field("size", &self.size);
    }
}

// struct Empty {}
#[derive(Debug, Clone)]
struct Empty {}
impl ::rustyswift_rt::SwiftDescription for Empty {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) {
        n.name("Empty");
    }
    fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) {
        m.ts_struct::<Self>();
    }
}

// enum Shape { case circle(radius: Double); case rectangle(width: Double, height: Double);
//              case triangle(Double, Double, Double); case dot }
#[derive(Debug, Clone)]
enum Shape {
    circle { radius: f64 },
    rectangle { width: f64, height: f64 },
    triangle(f64, f64, f64),
    dot,
}
impl ::rustyswift_rt::SwiftDescription for Shape {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) {
        n.name("Shape");
    }
    fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) {
        m.ts_enum::<Self>();
        match self {
            Shape::circle { radius } => {
                m.case("circle");
                m.field("radius", radius);
            }
            Shape::rectangle { width, height } => {
                m.case("rectangle");
                m.field("width", width);
                m.field("height", height);
            }
            Shape::triangle(__0, __1, __2) => {
                m.case("triangle");
                m.field("", __0);
                m.field("", __1);
                m.field("", __2);
            }
            Shape::dot => {
                m.case("dot");
            }
        }
    }
}

// enum Token { case number(Int); case word(String); case symbol(Character) }
#[derive(Debug, Clone)]
enum Token {
    number(i64),
    word(String),
    symbol(::rustyswift_rt::Character),
}
impl ::rustyswift_rt::SwiftDescription for Token {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) {
        n.name("Token");
    }
    fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) {
        m.ts_enum::<Self>();
        match self {
            Token::number(__0) => {
                m.case("number");
                m.field("", __0);
            }
            Token::word(__0) => {
                m.case("word");
                m.field("", __0);
            }
            Token::symbol(__0) => {
                m.case("symbol");
                m.field("", __0);
            }
        }
    }
}

// indirect enum Tree { case leaf; case node(Tree, Int, Tree) }
#[derive(Debug, Clone)]
enum Tree {
    leaf,
    node(Box<Tree>, i64, Box<Tree>),
}
impl ::rustyswift_rt::SwiftDescription for Tree {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) {
        n.name("Tree");
    }
    fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) {
        m.ts_enum::<Self>();
        match self {
            Tree::leaf => {
                m.case("leaf");
            }
            Tree::node(__0, __1, __2) => {
                m.case("node");
                m.field("", __0);
                m.field("", __1);
                m.field("", __2);
            }
        }
    }
}

// struct Box<T> { var value: T }   (generic: every parameter gets the SwiftDescription bound)
#[derive(Debug, Clone)]
struct Wrapper<T: Clone> {
    value: T,
}
impl<T: Clone + ::rustyswift_rt::SwiftDescription> ::rustyswift_rt::SwiftDescription for Wrapper<T> {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) {
        n.name("Wrapper");
        n.arg::<T>();
    }
    fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) {
        m.ts_struct::<Self>();
        m.field("value", &self.value);
    }
}

// struct Pair<A, B> { var first: A; var second: B }
#[derive(Debug, Clone)]
struct Pair<A: Clone, B: Clone> {
    first: A,
    second: B,
}
impl<A: Clone + ::rustyswift_rt::SwiftDescription, B: Clone + ::rustyswift_rt::SwiftDescription> ::rustyswift_rt::SwiftDescription
    for Pair<A, B>
{
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) {
        n.name("Pair");
        n.arg::<A>();
        n.arg::<B>();
    }
    fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) {
        m.ts_struct::<Self>();
        m.field("first", &self.first);
        m.field("second", &self.second);
    }
}

// struct Money: CustomStringConvertible { let cents: Int; var description: String { "$\(cents)" } }
#[derive(Debug, Clone)]
struct Money {
    cents: i64,
}
impl Money {
    pub fn description(&self) -> String {
        format!("${}", self.cents)
    }
}
impl ::std::fmt::Display for Money {
    fn fmt(&self, __f: &mut ::std::fmt::Formatter) -> ::std::fmt::Result {
        ::std::fmt::Formatter::write_str(__f, &Self::description(self))
    }
}
impl ::rustyswift_rt::SwiftDescription for Money {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) {
        n.name("Money");
    }
    fn description(&self) -> String {
        ::std::string::ToString::to_string(self)
    }
}

// enum Suit: CustomStringConvertible { case hearts, spades; var description … }
#[derive(Debug, Clone, PartialEq)]
enum Suit {
    hearts,
    spades,
}
impl Suit {
    pub fn description(&self) -> String {
        if *self == Suit::hearts { "H".into() } else { "S".into() }
    }
}
impl ::std::fmt::Display for Suit {
    fn fmt(&self, __f: &mut ::std::fmt::Formatter) -> ::std::fmt::Result {
        ::std::fmt::Formatter::write_str(__f, &Self::description(self))
    }
}
impl ::rustyswift_rt::SwiftDescription for Suit {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) {
        n.name("Suit");
    }
    fn description(&self) -> String {
        ::std::string::ToString::to_string(self)
    }
}

// A type the lowering emits no impl for (function-typed field): falls back to Debug/Display.
#[derive(Debug)]
struct NoImpl {
    a: i64,
}

#[test]
fn structs() {
    assert_eq!(describe(&Point { x: 1, y: 2 }), "Point(x: 1, y: 2)");
    assert_eq!(
        describe(&Person { name: "Ann".into(), age: 30, nickname: None }),
        "Person(name: \"Ann\", age: 30, nickname: nil)"
    );
    assert_eq!(
        describe(&Person { name: "Bob".into(), age: 25, nickname: Some("Bobby".into()) }),
        "Person(name: \"Bob\", age: 25, nickname: Optional(\"Bobby\"))"
    );
    // nested values are debugDescription'd: user types are module-qualified, as in Swift
    assert_eq!(
        describe(&Rect { origin: Point { x: 0, y: 1 }, size: 4 }),
        "Rect(origin: main.Point(x: 0, y: 1), size: 4)"
    );
    assert_eq!(describe(&Empty {}), "Empty()");
    let p = Point { x: 3, y: 4 };
    assert_eq!(format!("p = {}", describe(&p)), "p = Point(x: 3, y: 4)");
    assert_eq!(p.debugDescription(), "main.Point(x: 3, y: 4)");
}

#[test]
fn enums() {
    assert_eq!(describe(&Shape::circle { radius: 2.0 }), "circle(radius: 2.0)");
    assert_eq!(describe(&Shape::rectangle { width: 1.0, height: 2.0 }), "rectangle(width: 1.0, height: 2.0)");
    assert_eq!(describe(&Shape::triangle(1.0, 1.0, 1.0)), "triangle(1.0, 1.0, 1.0)");
    assert_eq!(describe(&Shape::dot), "dot");
    assert_eq!(describe(&Token::number(42)), "number(42)");
    assert_eq!(describe(&Token::word("hi".into())), "word(\"hi\")");
    assert_eq!(describe(&Token::symbol(::rustyswift_rt::Character::from_char('+'))), "symbol(\"+\")");
    assert_eq!(Shape::dot.debugDescription(), "main.Shape.dot");
    assert_eq!(Shape::circle { radius: 1.5 }.debugDescription(), "main.Shape.circle(radius: 1.5)");
    let t = Tree::node(Box::new(Tree::leaf), 1, Box::new(Tree::leaf));
    assert_eq!(describe(&t), "node(main.Tree.leaf, 1, main.Tree.leaf)");
}

#[test]
fn generics() {
    assert_eq!(describe(&Wrapper { value: 1i64 }), "Wrapper<Int>(value: 1)");
    assert_eq!(describe(&Wrapper { value: "a".to_string() }), "Wrapper<String>(value: \"a\")");
    assert_eq!(describe(&Wrapper { value: vec![1.5f64] }), "Wrapper<Array<Double>>(value: [1.5])");
    assert_eq!(describe(&Wrapper { value: Some(Point { x: 1, y: 2 }) }), "Wrapper<Optional<Point>>(value: Optional(main.Point(x: 1, y: 2)))");
    assert_eq!(
        Wrapper { value: 2i64 }.debugDescription(),
        "main.Wrapper<Swift.Int>(value: 2)"
    );
    assert_eq!(describe(&Pair { first: 1i64, second: (true, 'x') }), "Pair<Int, (Bool, Character)>(first: 1, second: (true, \"x\"))");
    assert_eq!(describe(&Wrapper { value: Wrapper { value: 0u8 } }), "Wrapper<Wrapper<UInt8>>(value: main.Wrapper<Swift.UInt8>(value: 0))");
}

#[test]
fn custom_string_convertible() {
    assert_eq!(describe(&Money { cents: 5 }), "$5");
    assert_eq!(describe(&vec![Money { cents: 100 }, Money { cents: 250 }]), "[$100, $250]");
    assert_eq!(describe(&Some(Money { cents: 99 })), "Optional($99)");
    assert_eq!(describe(&Suit::hearts), "H");
    assert_eq!(describe(&vec![Suit::spades]), "[S]");
    // the user's own `description` still wins for direct calls
    assert_eq!(Money { cents: 7 }.description(), "$7");
}

#[test]
fn containers_of_user_types() {
    assert_eq!(describe(&vec![Point { x: 1, y: 2 }]), "[main.Point(x: 1, y: 2)]");
    let none: Option<Point> = None;
    assert_eq!(describe(&none), "nil");
    assert_eq!(describe(&Some(Point { x: 1, y: 2 })), "Optional(main.Point(x: 1, y: 2))");
    assert_eq!(describe(&vec![Shape::dot]), "[main.Shape.dot]");
    let mut d = std::collections::HashMap::new();
    d.insert("k".to_string(), Point { x: 0, y: 0 });
    assert_eq!(describe(&d), "[\"k\": main.Point(x: 0, y: 0)]");
    assert_eq!(describe(&(Point { x: 1, y: 1 }, 2i64)), "(main.Point(x: 1, y: 1), 2)");
}

#[test]
fn fallbacks_unchanged() {
    // no SwiftDescription impl: Debug, as before
    assert_eq!((&::rustyswift_rt::Describe(&NoImpl { a: 1 })).ts_describe(), "NoImpl { a: 1 }");
    assert_eq!(describe(&vec![1i64, 2]), "[1, 2]");
    assert_eq!(describe(&Some(3i64)), "Optional(3)");
    let s: std::collections::HashSet<i64> = [7].into_iter().collect();
    assert_eq!(describe(&s), "[7]");
    assert_eq!(s.debugDescription(), "Set([7])");
    assert_eq!(describe(&FloatingPointRoundingRule::down), "down");
}

#[test]
fn type_names() {
    use rustyswift_rt::TypeName;
    assert_eq!(TypeName::of::<i64>(false), "Int");
    assert_eq!(TypeName::of::<Vec<Option<String>>>(false), "Array<Optional<String>>");
    assert_eq!(TypeName::of::<std::collections::HashMap<String, f64>>(true), "Swift.Dictionary<Swift.String, Swift.Double>");
    assert_eq!(TypeName::of::<(i64, Point)>(true), "(Swift.Int, main.Point)");
    assert_eq!(TypeName::of::<()>(false), "()");
}

// ---------------------------------------------------------------- String(x)

fn string_init<T: ?Sized>(x: &T) -> &T {
    x
}

#[test]
fn string_init_hook() {
    use rustyswift_rt::Character;
    let chars: Vec<Character> = vec![Character::from_char('a'), Character::from("e\u{301}"), Character::from_char('c')];
    assert_eq!((&&&::rustyswift_rt::StringInit(&chars)).ts_string(), "ae\u{301}c");
    let cs: Vec<char> = vec!['x', 'y'];
    assert_eq!((&&&::rustyswift_rt::StringInit(&cs)).ts_string(), "xy");
    let slice: &[Character] = &chars[..1];
    assert_eq!((&&&::rustyswift_rt::StringInit(slice)).ts_string(), "a");
    assert_eq!((&&&::rustyswift_rt::StringInit(&Character::from_char('q'))).ts_string(), "q");
    assert_eq!((&&&::rustyswift_rt::StringInit(&String::from("s"))).ts_string(), "s");
    assert_eq!((&&&::rustyswift_rt::StringInit(&42i64)).ts_string(), "42");
    assert_eq!((&&&::rustyswift_rt::StringInit(&2.5f64)).ts_string(), "2.5");
    assert_eq!((&&&::rustyswift_rt::StringInit(&vec![1i64, 2])).ts_string(), "[1, 2]");
    assert_eq!((&&&::rustyswift_rt::StringInit(&Point { x: 1, y: 2 })).ts_string(), "Point(x: 1, y: 2)");
    assert_eq!((&&&::rustyswift_rt::StringInit(&Money { cents: 3 })).ts_string(), "$3");
    assert_eq!((&&&::rustyswift_rt::StringInit(&NoImpl { a: 2 })).ts_string(), "NoImpl { a: 2 }");
    // the result of a runtime algorithm, as `String(s.map { … })` / `String(xs.compactMap { $0.first })`
    let word = String::from("abc");
    let up = word.ts_map(|__0| __0);
    assert_eq!((&&&::rustyswift_rt::StringInit(&up)).ts_string(), "abc");
    let firsts = vec![String::from("x"), String::from("y")].compactMap(|__0| ::rustyswift_rt::SwiftElements::ts_first_element(&*__0));
    assert_eq!((&&&::rustyswift_rt::StringInit(string_init(&firsts))).ts_string(), "xy");
    // String::from_iter works as well
    assert_eq!(String::from_iter(firsts), "xy");
}

#[test]
fn string_from_character_slice_and_range_contains() {
    use rustyswift_rt::{Character, StringInit, SubscriptGet};
    let chars: Vec<Character> = "hello".chars().map(Character::from).collect();
    let slice = SubscriptGet::ts_get(&chars, 1i64..3);
    assert_eq!((&&&StringInit(&slice)).ts_string(), "el");
    // `ClosedRange.contains` compares bounds only (#145)
    #[derive(PartialEq, PartialOrd, Clone, Copy)]
    struct V(i64);
    assert!(rustyswift_rt::ts_range_contains(&(V(1)..=V(3)), &V(3)));
    assert!(!rustyswift_rt::ts_range_contains(&(V(1)..V(3)), &V(3)));
}
