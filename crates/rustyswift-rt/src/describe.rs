//! Swift `description` and the `print`/interpolation formatting hook.
//!
//! The compiler lowers `print(x)` and `"\(x)"` to
//! `(&::rustyswift_rt::Describe(&x)).ts_describe()`. Autoref specialization picks,
//! in priority order:
//! 1. [`SwiftDescription`] (std types such as `Int`, `Double`, `String`,
//!    `[T]`, `T?` and `[K: V]`, formatted like Swift: `1.0`,
//!    `["a", "b"]`, `Optional(3)`, `nil`, `[1: "x"]`; and user structs and
//!    enums, whose generated impl gives Swift's default `Point(x: 1, y: 2)` /
//!    `circle(radius: 2.0)` through [`Mirror`], or forwards to the user's
//!    `description` for `CustomStringConvertible`),
//! 2. `Display` (user types conforming to `CustomStringConvertible` that have
//!    no `SwiftDescription` impl, `T: CustomStringConvertible` in generic code, and Rust
//!    types with a `Display`, the way Swift prefers `CustomStringConvertible` to reflection),
//! 3. [`RustContainer`]: an `Optional`, `Result`, dictionary or set of Rust values that only
//!    have `Debug` (`Optional(…)`, `success(…)`, `[k: v]`),
//! 4. `Debug` (anything else with a `Debug`: a crate's type, `@derive(Debug)`).
//!
//! Rust std's value types (paths, `Duration`, IP addresses, `BTreeMap`, …) have a
//! [`SwiftDescription`], so they also print Swift-style inside Swift containers.
//!
//! In a generic context only the bounds in scope count, so `T: Display` uses Display.
//!
//! `String(x)` (Swift `String.init(_:)`) is a second hook, [`StringInit`]:
//! a sequence of `Character`s is concatenated, anything else is described.

use std::collections::{HashMap, HashSet};
use std::fmt::{Debug, Display};

/// Swift `CustomStringConvertible.description` / `CustomDebugStringConvertible.debugDescription`
/// for std types, and Swift's default (reflection) description for user types.
///
/// An implementation overrides **either** `description` (std types, and user
/// types that conform to `CustomStringConvertible`) **or** `ts_reflect`
/// (user structs and enums, see [`Mirror`]). With neither, `description`
/// recurses forever.
pub trait SwiftDescription {
    /// Swift `description` (what `print` shows). Defaults to the [`Mirror`]
    /// rendering of [`ts_reflect`](SwiftDescription::ts_reflect).
    fn description(&self) -> String {
        Mirror::render(self, false)
    }
    /// Swift `debugDescription` (how an element is shown inside a collection
    /// or a field: strings are quoted, user type names are module-qualified).
    fn debugDescription(&self) -> String {
        Mirror::render(self, true)
    }
    /// Swift's default reflection: a user type records its fields or its enum
    /// case here (the generated impl of a struct or enum). The default records
    /// `description` as an opaque value.
    fn ts_reflect(&self, m: &mut Mirror) {
        m.opaque(self.description())
    }
    /// The Swift type name (`Int`, `Array<Int>`, `Point`, `Box<Int>`), for
    /// generic arguments of user types. Default: `_`.
    fn ts_type_name(n: &mut TypeName)
    where
        Self: Sized,
    {
        n.name("_")
    }
}

/// The module name Swift qualifies user types with in `debugDescription`
/// (`main.Point(x: 1, y: 2)` inside an Array). `swiftc file.swift` names an
/// executable's module `main` unless the file name is an identifier.
pub const MODULE_NAME: &str = "main";

/// Builder for a Swift type name, used by [`SwiftDescription::ts_type_name`].
/// Qualified names (`debugDescription`) prefix std types with `Swift.` and
/// user types with [`MODULE_NAME`].
pub struct TypeName {
    out: String,
    qualified: bool,
    args: usize,
}

impl TypeName {
    /// The (unqualified or qualified) Swift name of `T`.
    pub fn of<T: SwiftDescription>(qualified: bool) -> String {
        let mut n = TypeName { out: String::new(), qualified, args: 0 };
        T::ts_type_name(&mut n);
        n.finish()
    }
    /// Is this the qualified (`debugDescription`) form?
    pub fn is_qualified(&self) -> bool {
        self.qualified
    }
    /// A user type's base name (`"Point"`): `main.Point` when qualified.
    pub fn name(&mut self, name: &str) {
        if self.qualified && name != "_" {
            self.out.push_str(MODULE_NAME);
            self.out.push('.');
        }
        self.out.push_str(name);
    }
    /// A nested user type (`"Parser.Token"`): `Token`, or `main.Parser.Token` when qualified.
    pub fn nested(&mut self, path: &str) {
        if self.qualified {
            self.out.push_str(MODULE_NAME);
            self.out.push('.');
            self.out.push_str(path);
        } else {
            self.out.push_str(path.rsplit('.').next().unwrap_or(path));
        }
    }
    /// A type of a library module (`"Kit"`, `"Priority"` or `"Parser.Token"`): its last name,
    /// or `Kit.Priority` when qualified.
    pub fn in_module(&mut self, module: &str, path: &str) {
        if self.qualified {
            self.out.push_str(module);
            self.out.push('.');
            self.out.push_str(path);
        } else {
            self.out.push_str(path.rsplit('.').next().unwrap_or(path));
        }
    }
    /// A standard library type's base name (`"Int"`): `Swift.Int` when qualified.
    pub fn std(&mut self, name: &str) {
        if self.qualified {
            self.out.push_str("Swift.");
        }
        self.out.push_str(name);
    }
    /// Raw text, never qualified (tuple punctuation).
    pub fn raw(&mut self, text: &str) {
        self.out.push_str(text);
    }
    /// Appends the generic argument `T`: `Box` + `arg::<Int>()` → `Box<Int>`.
    pub fn arg<T: SwiftDescription>(&mut self) {
        self.out.push_str(if self.args == 0 { "<" } else { ", " });
        self.args += 1;
        let a = TypeName::of::<T>(self.qualified);
        self.out.push_str(&a);
    }
    fn finish(mut self) -> String {
        if self.args > 0 {
            self.out.push('>');
        }
        self.out
    }
}

#[derive(PartialEq)]
enum Shape {
    Opaque,
    Struct,
    Enum,
}

/// Swift's default `description` for user types, as `print` shows them:
///
/// | Swift value | `description` | `debugDescription` |
/// |---|---|---|
/// | struct `Point(x: 1, y: 2)` | `Point(x: 1, y: 2)` | `main.Point(x: 1, y: 2)` |
/// | generic `Box(value: 1)` | `Box<Int>(value: 1)` | `main.Box<Swift.Int>(value: 1)` |
/// | enum case `.dot` | `dot` | `main.Shape.dot` |
/// | `.circle(radius: 2.0)` | `circle(radius: 2.0)` | `main.Shape.circle(radius: 2.0)` |
/// | `.word("hi")`, `.pair(1, 2)` | `word("hi")`, `pair(1, 2)` | `main.Token.word("hi")` |
///
/// Field and payload values are always shown with their `debugDescription`
/// (strings quoted, `Optional(…)`/`nil`, nested user types qualified).
/// A generated [`SwiftDescription::ts_reflect`] calls [`ts_struct`](Mirror::ts_struct)
/// or [`ts_enum`](Mirror::ts_enum) + [`case`](Mirror::case) first, then
/// [`field`](Mirror::field) once per stored property / payload value.
pub struct Mirror {
    debug: bool,
    shape: Shape,
    head: String,
    fields: Vec<String>,
}

impl Mirror {
    /// Renders `v` through its [`SwiftDescription::ts_reflect`].
    pub fn render<T: SwiftDescription + ?Sized>(v: &T, debug: bool) -> String {
        let mut m = Mirror { debug, shape: Shape::Opaque, head: String::new(), fields: Vec::new() };
        v.ts_reflect(&mut m);
        m.finish()
    }
    /// Is this the `debugDescription` rendering?
    pub fn is_debug(&self) -> bool {
        self.debug
    }
    /// Starts a struct: `Point(` (`main.Point(` in debug).
    pub fn ts_struct<T: SwiftDescription>(&mut self) {
        self.shape = Shape::Struct;
        self.head = TypeName::of::<T>(self.debug);
    }
    /// Starts an enum value of type `T`; [`case`](Mirror::case) names the case.
    pub fn ts_enum<T: SwiftDescription>(&mut self) {
        self.shape = Shape::Enum;
        self.head = if self.debug { TypeName::of::<T>(true) + "." } else { String::new() };
    }
    /// The enum case name (`"circle"`).
    pub fn case(&mut self, name: &str) {
        self.head.push_str(name);
    }
    /// A stored property (struct) or payload value (enum). `label` is the
    /// field name or payload label; `""` for an unlabeled payload.
    pub fn field<V: SwiftDescription + ?Sized>(&mut self, label: &str, value: &V) {
        let v = value.debugDescription();
        self.fields.push(if label.is_empty() { v } else { format!("{label}: {v}") });
    }
    /// The whole rendering, already formatted (the default `ts_reflect`).
    pub fn opaque(&mut self, text: String) {
        self.shape = Shape::Opaque;
        self.head = text;
    }
    fn finish(self) -> String {
        match self.shape {
            Shape::Opaque => self.head,
            Shape::Enum if self.fields.is_empty() => self.head,
            Shape::Struct | Shape::Enum => format!("{}({})", self.head, self.fields.join(", ")),
        }
    }
}

macro_rules! display_descr {
    ($($t:ty => $n:literal),*) => {$(
        impl SwiftDescription for $t {
            fn description(&self) -> String { self.to_string() }
            fn debugDescription(&self) -> String { self.to_string() }
            fn ts_type_name(n: &mut TypeName) { n.std($n) }
        }
    )*};
}
display_descr!(
    i8 => "Int8", i16 => "Int16", i32 => "Int32", i64 => "Int", i128 => "Int128", isize => "Int",
    u8 => "UInt8", u16 => "UInt16", u32 => "UInt32", u64 => "UInt64", u128 => "UInt128", usize => "UInt",
    bool => "Bool"
);

/// Formats a float the way Swift does: `1.0`, `0.1`, `1e+16`, `1e-07`, `nan`, `inf`.
fn swift_float(debug: String) -> String {
    match debug.as_str() {
        "NaN" => return "nan".into(),
        "inf" | "-inf" => return debug,
        _ => {}
    }
    match debug.split_once('e') {
        None => debug,
        Some((mantissa, exp)) => {
            let (sign, digits) = match exp.strip_prefix('-') {
                Some(d) => ('-', d),
                None => ('+', exp),
            };
            format!("{mantissa}e{sign}{digits:0>2}")
        }
    }
}

impl SwiftDescription for f64 {
    fn description(&self) -> String {
        swift_float(format!("{self:?}"))
    }
    fn debugDescription(&self) -> String {
        self.description()
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("Double")
    }
}
impl SwiftDescription for f32 {
    fn description(&self) -> String {
        swift_float(format!("{self:?}"))
    }
    fn debugDescription(&self) -> String {
        self.description()
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("Float")
    }
}
impl SwiftDescription for char {
    fn description(&self) -> String {
        self.to_string()
    }
    fn debugDescription(&self) -> String {
        format!("\"{}\"", self.escape_debug())
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("Character")
    }
}
impl SwiftDescription for crate::character::Character {
    fn description(&self) -> String {
        self.as_str().to_string()
    }
    fn debugDescription(&self) -> String {
        crate::character::Character::debugDescription(self)
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("Character")
    }
}
impl SwiftDescription for str {
    fn description(&self) -> String {
        self.to_string()
    }
    fn debugDescription(&self) -> String {
        format!("\"{}\"", self.escape_debug())
    }
}
impl SwiftDescription for String {
    fn description(&self) -> String {
        self.clone()
    }
    fn debugDescription(&self) -> String {
        self.as_str().debugDescription()
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("String")
    }
}
impl SwiftDescription for () {
    fn description(&self) -> String {
        "()".into()
    }
    fn debugDescription(&self) -> String {
        "()".into()
    }
    fn ts_type_name(n: &mut TypeName) {
        n.raw("()")
    }
}
/// Swift `Never` (`Result<T, Never>`): it has no values.
impl SwiftDescription for ! {
    fn description(&self) -> String {
        *self
    }
    fn debugDescription(&self) -> String {
        *self
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("Never")
    }
}
impl<T: SwiftDescription> SwiftDescription for [T] {
    fn description(&self) -> String {
        let items: Vec<String> = self.iter().map(|e| e.debugDescription()).collect();
        format!("[{}]", items.join(", "))
    }
    fn debugDescription(&self) -> String {
        self.description()
    }
}
impl<T: SwiftDescription> SwiftDescription for Vec<T> {
    fn description(&self) -> String {
        self.as_slice().description()
    }
    fn debugDescription(&self) -> String {
        self.as_slice().description()
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("Array");
        n.arg::<T>();
    }
}
impl<T: SwiftDescription, const N: usize> SwiftDescription for [T; N] {
    fn description(&self) -> String {
        self.as_slice().description()
    }
    fn debugDescription(&self) -> String {
        self.as_slice().description()
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("Array");
        n.arg::<T>();
    }
}
impl<T: SwiftDescription> SwiftDescription for Option<T> {
    fn description(&self) -> String {
        match self {
            Some(x) => format!("Optional({})", x.debugDescription()),
            None => "nil".into(),
        }
    }
    fn debugDescription(&self) -> String {
        self.description()
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("Optional");
        n.arg::<T>();
    }
}
impl<K: SwiftDescription, V: SwiftDescription> SwiftDescription for HashMap<K, V> {
    fn description(&self) -> String {
        if self.is_empty() {
            return "[:]".into();
        }
        let items: Vec<String> = self
            .iter()
            .map(|(k, v)| format!("{}: {}", k.debugDescription(), v.debugDescription()))
            .collect();
        format!("[{}]", items.join(", "))
    }
    fn debugDescription(&self) -> String {
        self.description()
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("Dictionary");
        n.arg::<K>();
        n.arg::<V>();
    }
}
impl<T: SwiftDescription> SwiftDescription for HashSet<T> {
    /// Swift `Set` description: `[1, 2, 3]` (hash order).
    fn description(&self) -> String {
        let items: Vec<String> = self.iter().map(|e| e.debugDescription()).collect();
        format!("[{}]", items.join(", "))
    }
    fn debugDescription(&self) -> String {
        format!("Set({})", self.description())
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("Set");
        n.arg::<T>();
    }
}
macro_rules! tuple_descr {
    ($(($($n:tt $T:ident),+))*) => {$(
        impl<$($T: SwiftDescription),+> SwiftDescription for ($($T,)+) {
            fn description(&self) -> String {
                let items: Vec<String> = vec![$(self.$n.debugDescription()),+];
                format!("({})", items.join(", "))
            }
            fn debugDescription(&self) -> String {
                self.description()
            }
            fn ts_type_name(n: &mut TypeName) {
                let items: Vec<String> = vec![$(TypeName::of::<$T>(n.is_qualified())),+];
                n.raw(&format!("({})", items.join(", ")));
            }
        }
    )*};
}
tuple_descr!((0 A, 1 B) (0 A, 1 B, 2 C) (0 A, 1 B, 2 C, 3 D) (0 A, 1 B, 2 C, 3 D, 4 E) (0 A, 1 B, 2 C, 3 D, 4 E, 5 F));
impl<T: SwiftDescription + ?Sized> SwiftDescription for &T {
    fn description(&self) -> String {
        (**self).description()
    }
    fn debugDescription(&self) -> String {
        (**self).debugDescription()
    }
    fn ts_reflect(&self, m: &mut Mirror) {
        (**self).ts_reflect(m)
    }
}
impl<T: SwiftDescription + ?Sized> SwiftDescription for &mut T {
    fn description(&self) -> String {
        (**self).description()
    }
    fn debugDescription(&self) -> String {
        (**self).debugDescription()
    }
    fn ts_reflect(&self, m: &mut Mirror) {
        (**self).ts_reflect(m)
    }
}
/// Swift `Range`: `0..<3`, and `Range(0..<3)` as `debugDescription`.
impl<T: SwiftDescription> SwiftDescription for std::ops::Range<T> {
    fn description(&self) -> String {
        format!("{}..<{}", self.start.description(), self.end.description())
    }
    fn debugDescription(&self) -> String {
        format!("Range({}..<{})", self.start.debugDescription(), self.end.debugDescription())
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("Range");
        n.arg::<T>();
    }
}
/// Swift `ClosedRange`: `1...3`, and `ClosedRange(1...3)` as `debugDescription`.
impl<T: SwiftDescription> SwiftDescription for std::ops::RangeInclusive<T> {
    fn description(&self) -> String {
        format!("{}...{}", self.start().description(), self.end().description())
    }
    fn debugDescription(&self) -> String {
        format!("ClosedRange({}...{})", self.start().debugDescription(), self.end().debugDescription())
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("ClosedRange");
        n.arg::<T>();
    }
}
/// Swift `PartialRangeFrom` (`1...`): `PartialRangeFrom<Int>(lowerBound: 1)`.
impl<T: SwiftDescription> SwiftDescription for std::ops::RangeFrom<T> {
    fn ts_reflect(&self, m: &mut Mirror) {
        m.ts_struct::<Self>();
        m.field("lowerBound", &self.start);
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("PartialRangeFrom");
        n.arg::<T>();
    }
}
/// Swift `PartialRangeUpTo` (`..<3`): `PartialRangeUpTo<Int>(upperBound: 3)`.
impl<T: SwiftDescription> SwiftDescription for std::ops::RangeTo<T> {
    fn ts_reflect(&self, m: &mut Mirror) {
        m.ts_struct::<Self>();
        m.field("upperBound", &self.end);
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("PartialRangeUpTo");
        n.arg::<T>();
    }
}
/// Swift `PartialRangeThrough` (`...3`): `PartialRangeThrough<Int>(upperBound: 3)`.
impl<T: SwiftDescription> SwiftDescription for std::ops::RangeToInclusive<T> {
    fn ts_reflect(&self, m: &mut Mirror) {
        m.ts_struct::<Self>();
        m.field("upperBound", &self.end);
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("PartialRangeThrough");
        n.arg::<T>();
    }
}
/// Swift `Result`: `success(3)`, `failure(main.E.bad)`; qualified as
/// `Swift.Result<Swift.Int, main.E>.success(3)` in `debugDescription`.
impl<T: SwiftDescription, E: SwiftDescription> SwiftDescription for Result<T, E> {
    fn ts_reflect(&self, m: &mut Mirror) {
        m.ts_enum::<Self>();
        match self {
            Ok(v) => {
                m.case("success");
                m.field("", v);
            }
            Err(e) => {
                m.case("failure");
                m.field("", e);
            }
        }
    }
    fn ts_type_name(n: &mut TypeName) {
        n.std("Result");
        n.arg::<T>();
        n.arg::<E>();
    }
}
/// Rust std's error types (and `std.io.ErrorKind`), so that a `Result` holding one prints the way
/// Swift prints a `Result`: `success(7)`, `failure(ParseIntError { kind: InvalidDigit })` (#427).
/// `description` is the error's `Display` text (what `print(error)` shows), and
/// `debugDescription`, used inside a container or an enum payload, is its `Debug` form.
macro_rules! std_error_description {
    ($($t:ty => $name:literal),* $(,)?) => {$(
        impl SwiftDescription for $t {
            fn description(&self) -> String {
                self.to_string()
            }
            fn debugDescription(&self) -> String {
                format!("{self:?}")
            }
            fn ts_type_name(n: &mut TypeName) {
                n.raw($name);
            }
        }
    )*};
}
std_error_description! {
    std::io::Error => "std.io.Error",
    std::io::ErrorKind => "std.io.ErrorKind",
    std::num::ParseIntError => "std.num.ParseIntError",
    std::num::ParseFloatError => "std.num.ParseFloatError",
    std::num::TryFromIntError => "std.num.TryFromIntError",
    std::str::ParseBoolError => "std.str.ParseBoolError",
    std::str::Utf8Error => "std.str.Utf8Error",
    std::string::FromUtf8Error => "std.string.FromUtf8Error",
    std::char::ParseCharError => "std.char.ParseCharError",
    std::char::TryFromCharError => "std.char.TryFromCharError",
    std::fmt::Error => "std.fmt.Error",
    std::env::VarError => "std.env.VarError",
    std::net::AddrParseError => "std.net.AddrParseError",
    std::time::SystemTimeError => "std.time.SystemTimeError",
    std::sync::mpsc::RecvError => "std.sync.mpsc.RecvError",
    std::sync::mpsc::TryRecvError => "std.sync.mpsc.TryRecvError",
    std::ffi::NulError => "std.ffi.NulError",
}

// Rust std value types with a `Display` (#427, gap 5): `description` is the `Display` text, as
// at the top level, and `debugDescription` (an element or a payload) the `Debug` form, so that
// `[ip]` and `Optional(ip)` print like a Swift container of a `CustomStringConvertible` value.
std_error_description! {
    std::net::IpAddr => "std.net.IpAddr",
    std::net::Ipv4Addr => "std.net.Ipv4Addr",
    std::net::Ipv6Addr => "std.net.Ipv6Addr",
    std::net::SocketAddr => "std.net.SocketAddr",
    std::net::SocketAddrV4 => "std.net.SocketAddrV4",
    std::net::SocketAddrV6 => "std.net.SocketAddrV6",
}

/// Rust std value types with only a `Debug` (#427, gap 5): both descriptions are the `Debug` form
/// (`1.5s` for a `Duration`, `Less` for an `Ordering`).
macro_rules! std_debug_description {
    ($($t:ty => $name:literal),* $(,)?) => {$(
        impl SwiftDescription for $t {
            fn description(&self) -> String {
                format!("{self:?}")
            }
            fn debugDescription(&self) -> String {
                format!("{self:?}")
            }
            fn ts_type_name(n: &mut TypeName) {
                n.raw($name);
            }
        }
    )*};
}
std_debug_description! {
    std::time::Duration => "std.time.Duration",
    std::time::Instant => "std.time.Instant",
    std::time::SystemTime => "std.time.SystemTime",
    std::thread::ThreadId => "std.thread.ThreadId",
    std::cmp::Ordering => "std.cmp.Ordering",
}

/// Paths and OS strings (#427, gap 5): `description` is the text (`/tmp/a.txt`, what
/// `path.display()` shows, invalid UTF-8 replaced by U+FFFD) and `debugDescription` the quoted
/// `Debug` form (`"/tmp/a.txt"`), the way a Swift `String` prints alone and inside an Array.
macro_rules! std_text_description {
    ($($t:ty => $name:literal),* $(,)?) => {$(
        impl SwiftDescription for $t {
            fn description(&self) -> String {
                self.to_string_lossy().into_owned()
            }
            fn debugDescription(&self) -> String {
                format!("{self:?}")
            }
            fn ts_type_name(n: &mut TypeName) {
                n.raw($name);
            }
        }
    )*};
    ($($t:ty),* $(,)?) => {$(
        impl SwiftDescription for $t {
            fn description(&self) -> String {
                self.to_string_lossy().into_owned()
            }
            fn debugDescription(&self) -> String {
                format!("{self:?}")
            }
        }
    )*};
}
std_text_description! {
    std::path::PathBuf => "std.path.PathBuf",
    std::ffi::OsString => "std.ffi.OsString",
    std::ffi::CString => "std.ffi.CString",
}
std_text_description!(std::path::Path, std::ffi::OsStr, std::ffi::CStr);
impl SwiftDescription for std::path::Display<'_> {
    fn description(&self) -> String {
        self.to_string()
    }
    fn debugDescription(&self) -> String {
        format!("{self:?}")
    }
}

/// Swift's collection format for `[a, b]` (each element's `debugDescription`).
fn swift_list<'a, T: SwiftDescription + 'a>(items: impl Iterator<Item = &'a T>) -> String {
    let items: Vec<String> = items.map(|e| e.debugDescription()).collect();
    format!("[{}]", items.join(", "))
}
/// Swift's dictionary format: `[k: v, …]`, `[:]` when empty.
fn swift_map<'a, K: SwiftDescription + 'a, V: SwiftDescription + 'a>(items: impl Iterator<Item = (&'a K, &'a V)>) -> String {
    let items: Vec<String> = items.map(|(k, v)| format!("{}: {}", k.debugDescription(), v.debugDescription())).collect();
    if items.is_empty() { "[:]".into() } else { format!("[{}]", items.join(", ")) }
}

/// Rust std's other collections print like the Swift collection of the same shape (#427, gap 5):
/// `VecDeque`, `LinkedList` and `BTreeSet` as an Array (`[1, 2]`), `BTreeMap` as a Dictionary
/// (`[1: "one"]`).
macro_rules! std_list_description {
    ($($t:ident => $name:literal),* $(,)?) => {$(
        impl<T: SwiftDescription> SwiftDescription for std::collections::$t<T> {
            fn description(&self) -> String {
                swift_list(self.iter())
            }
            fn debugDescription(&self) -> String {
                self.description()
            }
            fn ts_type_name(n: &mut TypeName) {
                n.raw($name);
                n.arg::<T>();
            }
        }
    )*};
}
std_list_description! {
    VecDeque => "std.collections.VecDeque",
    LinkedList => "std.collections.LinkedList",
    BTreeSet => "std.collections.BTreeSet",
}
impl<K: SwiftDescription, V: SwiftDescription> SwiftDescription for std::collections::BTreeMap<K, V> {
    fn description(&self) -> String {
        swift_map(self.iter())
    }
    fn debugDescription(&self) -> String {
        self.description()
    }
    fn ts_type_name(n: &mut TypeName) {
        n.raw("std.collections.BTreeMap");
        n.arg::<K>();
        n.arg::<V>();
    }
}

/// `any Error` (`Box<dyn Error>`, untyped `throws`): the error's own text (its `Display`, which
/// for a rustyswift error type is its Swift `description`). Swift would print the dynamic type's
/// qualified `debugDescription` inside a container (`failure(main.E.bad)`); there is no runtime
/// type information here, so it is `failure(bad)`.
impl SwiftDescription for dyn std::error::Error {
    fn description(&self) -> String {
        self.to_string()
    }
    fn debugDescription(&self) -> String {
        self.to_string()
    }
}
/// `any Error` as a value (`crate::errors::SwiftError`): the error it holds.
impl SwiftDescription for crate::errors::SwiftError {
    fn description(&self) -> String {
        self.get().to_string()
    }
    fn debugDescription(&self) -> String {
        self.get().to_string()
    }
}
/// `Box<T>` is how `indirect` enum payloads are stored: it is transparent.
impl<T: SwiftDescription + ?Sized> SwiftDescription for Box<T> {
    fn description(&self) -> String {
        (**self).description()
    }
    fn debugDescription(&self) -> String {
        (**self).debugDescription()
    }
    fn ts_reflect(&self, m: &mut Mirror) {
        (**self).ts_reflect(m)
    }
}

/// A value of a type parameter constrained by `CustomStringConvertible`, erased (#423). An
/// `open` generic method `func m<T: CustomStringConvertible>(_ t: T)` dispatches through a slot
/// of its class's trait that takes this in place of `T`, so another module's subclass can
/// override it; the bodies run with `T = AnyDescription`. It describes itself as its value does.
#[derive(Clone)]
pub struct AnyDescription(std::rc::Rc<dyn DescriptionValue>);

#[doc(hidden)]
pub trait DescriptionValue: Display + SwiftDescription {}
impl<T: Display + SwiftDescription + ?Sized> DescriptionValue for T {}

impl AnyDescription {
    pub fn new<T: Display + SwiftDescription + 'static>(v: T) -> Self {
        AnyDescription(std::rc::Rc::new(v))
    }
}

impl Display for AnyDescription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&*self.0, f)
    }
}

impl Debug for AnyDescription {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.debugDescription())
    }
}

impl SwiftDescription for AnyDescription {
    fn description(&self) -> String {
        self.0.description()
    }
    fn debugDescription(&self) -> String {
        self.0.debugDescription()
    }
    fn ts_reflect(&self, m: &mut Mirror) {
        self.0.ts_reflect(m)
    }
}

/// Wrapper for the `print`/interpolation hook:
/// `(&::rustyswift_rt::Describe(&x)).ts_describe()`.
pub struct Describe<'a, T: ?Sized>(pub &'a T);

impl<T: ?Sized> Clone for Describe<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: ?Sized> Copy for Describe<'_, T> {}

/// Priority 1: [`SwiftDescription`]. The receiver `&Describe<T>` matches at the
/// first, by-value probe step.
pub trait DescribeSwift {
    /// The Swift rendering of the wrapped value.
    fn ts_describe(&self) -> String;
}
impl<T: SwiftDescription + ?Sized> DescribeSwift for Describe<'_, T> {
    fn ts_describe(&self) -> String {
        self.0.description()
    }
}

/// Priority 2: `Display`. The receiver `&&Describe<T>` matches at the autoref step.
pub trait DescribeDisplay {
    /// The `Display` rendering of the wrapped value.
    fn ts_describe(&self) -> String;
}
impl<T: Display + ?Sized> DescribeDisplay for &Describe<'_, T> {
    fn ts_describe(&self) -> String {
        self.0.to_string()
    }
}

/// A Swift-shaped container (`Optional`, `Result`, a dictionary or a set) of Rust values that
/// have no [`SwiftDescription`], only `Debug` (a crate's type, #427 gap 5). Printed at the top level
/// with the container's Swift format and each value's `Debug` form, the way Swift shows a
/// payload's `debugDescription`: `Optional(Point { x: 1 })`, `success(…)`, `["a": …]`. Inside
/// another container it falls back to `Debug` as a whole: choosing per element needs
/// specialization.
#[doc(hidden)]
pub trait RustContainer {
    /// The Swift format of the container; `debug` is `debugDescription` (`Set([…])`).
    fn ts_rust_describe(&self, debug: bool) -> String;
}
impl<T: Debug> RustContainer for Option<T> {
    fn ts_rust_describe(&self, _: bool) -> String {
        match self {
            Some(x) => format!("Optional({x:?})"),
            None => "nil".into(),
        }
    }
}
impl<T: Debug, E: Debug> RustContainer for Result<T, E> {
    fn ts_rust_describe(&self, _: bool) -> String {
        match self {
            Ok(x) => format!("success({x:?})"),
            Err(e) => format!("failure({e:?})"),
        }
    }
}
fn rust_map<'a, K: Debug + 'a, V: Debug + 'a>(items: impl Iterator<Item = (&'a K, &'a V)>) -> String {
    let items: Vec<String> = items.map(|(k, v)| format!("{k:?}: {v:?}")).collect();
    if items.is_empty() { "[:]".into() } else { format!("[{}]", items.join(", ")) }
}
fn rust_list<'a, T: Debug + 'a>(items: impl Iterator<Item = &'a T>) -> String {
    let items: Vec<String> = items.map(|e| format!("{e:?}")).collect();
    format!("[{}]", items.join(", "))
}
impl<K: Debug, V: Debug, S> RustContainer for HashMap<K, V, S> {
    fn ts_rust_describe(&self, _: bool) -> String {
        rust_map(self.iter())
    }
}
impl<K: Debug, V: Debug> RustContainer for std::collections::BTreeMap<K, V> {
    fn ts_rust_describe(&self, _: bool) -> String {
        rust_map(self.iter())
    }
}
impl<T: Debug, S> RustContainer for HashSet<T, S> {
    fn ts_rust_describe(&self, debug: bool) -> String {
        let l = rust_list(self.iter());
        if debug { format!("Set({l})") } else { l }
    }
}
impl<T: Debug> RustContainer for std::collections::BTreeSet<T> {
    fn ts_rust_describe(&self, _: bool) -> String {
        rust_list(self.iter())
    }
}

/// Priority 3: a [`RustContainer`]. The receiver `&mut &Describe<T>` matches at the mutable
/// autoref step (the receiver expression is a temporary, so it may be borrowed mutably).
pub trait DescribeContainer {
    /// The Swift format of the container, with its values' `Debug` form.
    fn ts_describe(&mut self) -> String;
}
impl<T: RustContainer + ?Sized> DescribeContainer for &Describe<'_, T> {
    fn ts_describe(&mut self) -> String {
        self.0.ts_rust_describe(false)
    }
}

/// Priority 4: `Debug`. The receiver `Describe<T>` (by value, it is `Copy`)
/// matches only after one autoderef.
pub trait DescribeDebug {
    /// The `Debug` rendering of the wrapped value.
    fn ts_describe(self) -> String;
}
impl<T: Debug + ?Sized> DescribeDebug for Describe<'_, T> {
    fn ts_describe(self) -> String {
        format!("{:?}", self.0)
    }
}

/// Wrapper for the `debugPrint` hook: `(&::rustyswift_rt::DebugDescribe(&x)).ts_debug_describe()`.
/// Autoref specialization picks `debugDescription` ([`SwiftDescription`]), then a
/// [`RustContainer`], then `Debug`, then `Display`: Swift's `debugPrint` prefers
/// `CustomDebugStringConvertible`, whose Rust counterpart is `Debug`.
pub struct DebugDescribe<'a, T: ?Sized>(pub &'a T);

impl<T: ?Sized> Clone for DebugDescribe<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: ?Sized> Copy for DebugDescribe<'_, T> {}

/// Priority 1 of [`DebugDescribe`]: [`SwiftDescription::debugDescription`].
pub trait DebugDescribeSwift {
    /// The Swift `debugDescription` of the wrapped value.
    fn ts_debug_describe(&self) -> String;
}
impl<T: SwiftDescription + ?Sized> DebugDescribeSwift for DebugDescribe<'_, T> {
    fn ts_debug_describe(&self) -> String {
        self.0.debugDescription()
    }
}
/// Priority 2 of [`DebugDescribe`]: a [`RustContainer`] (autoref step).
pub trait DebugDescribeContainer {
    /// The Swift format of the container, with its values' `Debug` form.
    fn ts_debug_describe(&self) -> String;
}
impl<T: RustContainer + ?Sized> DebugDescribeContainer for &DebugDescribe<'_, T> {
    fn ts_debug_describe(&self) -> String {
        self.0.ts_rust_describe(true)
    }
}
/// Priority 3 of [`DebugDescribe`]: `Debug` (mutable autoref step).
pub trait DebugDescribeDebug {
    /// The `Debug` rendering of the wrapped value.
    fn ts_debug_describe(&mut self) -> String;
}
impl<T: Debug + ?Sized> DebugDescribeDebug for &DebugDescribe<'_, T> {
    fn ts_debug_describe(&mut self) -> String {
        format!("{:?}", self.0)
    }
}
/// Priority 4 of [`DebugDescribe`]: `Display` (by value, after one autoderef).
pub trait DebugDescribeDisplay {
    /// The `Display` rendering of the wrapped value.
    fn ts_debug_describe(self) -> String;
}
impl<T: Display + ?Sized> DebugDescribeDisplay for DebugDescribe<'_, T> {
    fn ts_debug_describe(self) -> String {
        self.0.to_string()
    }
}

/// Wrapper for the `String(x)` hook (Swift `String.init(_:)`, unlabeled):
/// `(&&&::rustyswift_rt::StringInit(&x)).ts_string()`. Autoref specialization picks:
/// 1. [`StringInitChars`]: a sequence of characters (`[Character]`, `[char]`,
///    `String`, `str`, `Character`, `char`) → the characters concatenated
///    (`String(["a", "b"])` is `"ab"`, not `["a", "b"]`),
/// 2. [`SwiftDescription`], 3. `Display`, 4. `Debug`, as for `print`
///    (`String(42)` is `"42"`).
pub struct StringInit<'a, T: ?Sized>(pub &'a T);

impl<T: ?Sized> Clone for StringInit<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: ?Sized> Copy for StringInit<'_, T> {}

/// A value whose `String(x)` is the concatenation of its characters.
pub trait CharacterSequence {
    /// Appends the characters to `out`.
    fn ts_push_chars(&self, out: &mut String);
}
impl CharacterSequence for crate::character::Character {
    fn ts_push_chars(&self, out: &mut String) {
        out.push_str(self.as_str())
    }
}
impl CharacterSequence for char {
    fn ts_push_chars(&self, out: &mut String) {
        out.push(*self)
    }
}
impl CharacterSequence for str {
    fn ts_push_chars(&self, out: &mut String) {
        out.push_str(self)
    }
}
impl CharacterSequence for String {
    fn ts_push_chars(&self, out: &mut String) {
        out.push_str(self)
    }
}
impl CharacterSequence for [crate::character::Character] {
    fn ts_push_chars(&self, out: &mut String) {
        self.iter().for_each(|c| out.push_str(c.as_str()))
    }
}
impl CharacterSequence for [char] {
    fn ts_push_chars(&self, out: &mut String) {
        out.extend(self.iter())
    }
}
impl<T> CharacterSequence for Vec<T>
where
    [T]: CharacterSequence,
{
    fn ts_push_chars(&self, out: &mut String) {
        self.as_slice().ts_push_chars(out)
    }
}
impl<T, const N: usize> CharacterSequence for [T; N]
where
    [T]: CharacterSequence,
{
    fn ts_push_chars(&self, out: &mut String) {
        self.as_slice().ts_push_chars(out)
    }
}
impl<T> CharacterSequence for crate::slice::ArraySlice<T>
where
    [T]: CharacterSequence,
{
    fn ts_push_chars(&self, out: &mut String) {
        self[..].ts_push_chars(out)
    }
}
impl<T: CharacterSequence + ?Sized> CharacterSequence for &T {
    fn ts_push_chars(&self, out: &mut String) {
        (**self).ts_push_chars(out)
    }
}

/// `String(x)` priority 1: concatenate a sequence of characters.
pub trait StringInitChars {
    /// The characters of the wrapped value, as a String.
    fn ts_string(&self) -> String;
}
impl<T: CharacterSequence + ?Sized> StringInitChars for &&StringInit<'_, T> {
    fn ts_string(&self) -> String {
        let mut out = String::new();
        self.0.ts_push_chars(&mut out);
        out
    }
}
/// `String(x)` priority 2: [`SwiftDescription`].
pub trait StringInitSwift {
    /// `description` of the wrapped value.
    fn ts_string(&self) -> String;
}
impl<T: SwiftDescription + ?Sized> StringInitSwift for &StringInit<'_, T> {
    fn ts_string(&self) -> String {
        self.0.description()
    }
}
/// `String(x)` priority 3: `Display`.
pub trait StringInitDisplay {
    /// `Display` of the wrapped value.
    fn ts_string(&self) -> String;
}
impl<T: Display + ?Sized> StringInitDisplay for StringInit<'_, T> {
    fn ts_string(&self) -> String {
        self.0.to_string()
    }
}
/// `String(x)` priority 4: `Debug`.
pub trait StringInitDebug {
    /// `Debug` of the wrapped value.
    fn ts_string(self) -> String;
}
impl<T: Debug + ?Sized> StringInitDebug for StringInit<'_, T> {
    fn ts_string(self) -> String {
        format!("{:?}", self.0)
    }
}

/// The value of Swift `type(of: x)`: prints the type's name (`Int`, `Array<Double>`, `Point`),
/// qualified (`Swift.Int`) inside a collection, as Swift prints a metatype.
pub struct Metatype<T: ?Sized>(std::marker::PhantomData<fn() -> Box<T>>);

impl<T: ?Sized> Clone for Metatype<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: ?Sized> Copy for Metatype<T> {}
impl<T: ?Sized> PartialEq for Metatype<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl<T: SwiftDescription> SwiftDescription for Metatype<T> {
    fn description(&self) -> String {
        TypeName::of::<T>(false)
    }
    fn debugDescription(&self) -> String {
        TypeName::of::<T>(true)
    }
    fn ts_type_name(n: &mut TypeName) {
        let inner = TypeName::of::<T>(n.is_qualified());
        n.raw(&inner);
        n.raw(".Type");
    }
}

impl<T: ?Sized> Default for Metatype<T> {
    fn default() -> Self {
        Metatype(std::marker::PhantomData)
    }
}
impl<T: ?Sized> std::fmt::Debug for Metatype<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&swift_type_name(std::any::type_name::<T>(), false))
    }
}

/// `T.self`: the metatype value of `T` (`print(Int.self)` shows `Int`).
pub fn ts_metatype<T: ?Sized>() -> Metatype<T> {
    Metatype(std::marker::PhantomData)
}

/// `Self.self` where `Self` is not known to be [`SwiftDescription`] (a protocol extension).
pub fn ts_erased_metatype<T: ?Sized>() -> ErasedMetatype {
    ErasedMetatype(std::any::type_name::<T>())
}

/// Swift `type(of:)`: `::rustyswift_rt::ts_type_of(&x)`.
pub fn ts_type_of<T: SwiftDescription>(_: &T) -> Metatype<T> {
    Metatype(std::marker::PhantomData)
}

/// `type(of: self)` where the type is not known to be [`SwiftDescription`] (`Self` in a protocol
/// extension): prints the Swift spelling of the Rust type's name (`Circle`, `Stack<Int>`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ErasedMetatype(&'static str);

impl SwiftDescription for ErasedMetatype {
    fn description(&self) -> String {
        // (a class's `NAME`, `main.Cat`, from `ts_erased_type_named`: as [`ClassMetatype`])
        if !self.0.contains("::")
            && let Some((_, name)) = self.0.split_once('.')
        {
            return name.to_string();
        }
        swift_type_name(self.0, false)
    }
    fn debugDescription(&self) -> String {
        if !self.0.contains("::") && self.0.contains('.') {
            return self.0.to_string();
        }
        swift_type_name(self.0, true)
    }
}

/// `type(of: x)` for an `x` whose type is not known to be [`SwiftDescription`].
/// A class reference (`Rc<dyn Animal__Class>` in a protocol extension of a hierarchy class)
/// names its dynamic class.
pub fn ts_erased_type_of<T: ?Sized>(x: &T) -> ErasedMetatype {
    ErasedMetatype(<T as ErasedTypeOf>::ts_erased_type_name(x))
}

trait ErasedTypeOf {
    fn ts_erased_type_name(&self) -> &'static str;
}
impl<T: ?Sized> ErasedTypeOf for T {
    default fn ts_erased_type_name(&self) -> &'static str {
        std::any::type_name::<T>()
    }
}
impl<T: ?Sized + crate::class::ClassObject> ErasedTypeOf for T {
    fn ts_erased_type_name(&self) -> &'static str {
        self.ts_class_name()
    }
}

/// `type(of: x)` of an `any P`: the metatype named by the value's own Rust type.
pub fn ts_erased_type_named(name: &'static str) -> ErasedMetatype {
    ErasedMetatype(name)
}

/// `main::Stack<i64>` → `Stack<Int>`; `alloc::rc::Rc<main::Dog>` → `Dog` (a class reference).
/// The Rust path tells the program's types (kept by name, `main.Stack` when `qualified`) from
/// the standard ones and the runtime's wrappers, so a user type named `Box` or `Vec` is itself.
fn swift_type_name(rust: &str, qualified: bool) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if word.is_empty() {
            return;
        }
        let last = word.rsplit("::").next().unwrap_or(word).to_string();
        let std_name = |n: &str| if qualified { format!("Swift.{n}") } else { n.to_string() };
        let name = if !word.contains("::") {
            match last.as_str() {
                "i64" | "isize" => std_name("Int"),
                "i32" => std_name("Int32"),
                "i16" => std_name("Int16"),
                "i8" => std_name("Int8"),
                "usize" => std_name("UInt"),
                "u64" => std_name("UInt64"),
                "u32" => std_name("UInt32"),
                "u16" => std_name("UInt16"),
                "u8" => std_name("UInt8"),
                "f64" => std_name("Double"),
                "f32" => std_name("Float"),
                "bool" => std_name("Bool"),
                "char" => std_name("Character"),
                "str" => std_name("String"),
                other => other.to_string(),
            }
        } else {
            let root = word.split("::").next().unwrap_or("");
            match (root, last.as_str()) {
                ("alloc", "Rc" | "Box" | "Arc") | ("rustyswift_rt", "Field") => "\u{0}".to_string(),
                ("alloc", "Vec") => std_name("Array"),
                ("core" | "std", "Option") => std_name("Optional"),
                ("std" | "indexmap", "HashMap" | "IndexMap") => std_name("Dictionary"),
                ("std" | "indexmap", "HashSet" | "IndexSet") => std_name("Set"),
                ("alloc" | "core" | "std" | "rustyswift_rt", n) => std_name(n),
                // (a nested type, hoisted as `Outer__nested__Inner`: `Inner`, `main.Outer.Inner`)
                (_, n) if qualified => format!("{MODULE_NAME}.{}", n.replace("__nested__", ".")),
                (_, n) => n.rsplit("__nested__").next().unwrap_or(n).to_string(),
            }
        };
        out.push_str(&name);
        word.clear();
    };
    for c in rust.chars() {
        if c.is_alphanumeric() || c == '_' || c == ':' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    // a reference wrapper (`Rc<Dog>`) prints as what it refers to
    while let Some(i) = out.find("\u{0}<") {
        let mut depth = 0;
        let mut end = None;
        for (j, c) in out[i + 1..].char_indices() {
            match c {
                '<' => depth += 1,
                '>' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i + 1 + j);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        out.replace_range(end..end + 1, "");
        out.replace_range(i..i + 2, "");
    }
    out.replace('\u{0}', "")
}

#[cfg(test)]
mod erased_type_name_tests {
    use super::swift_type_name;

    #[test]
    fn swift_spelling() {
        assert_eq!(swift_type_name("main::Circle", false), "Circle");
        assert_eq!(swift_type_name("main::Stack<i64>", false), "Stack<Int>");
        assert_eq!(swift_type_name("alloc::rc::Rc<main::Dog>", false), "Dog");
        assert_eq!(swift_type_name("main::Pair<alloc::vec::Vec<f64>, bool>", false), "Pair<Array<Double>, Bool>");
        // the program's own `Box`, `Field` and `Vec` are not the runtime's
        assert_eq!(swift_type_name("main::Box<core::option::Option<i64>>", false), "Box<Optional<Int>>");
        assert_eq!(swift_type_name("main::Field", false), "Field");
        assert_eq!(swift_type_name("main::Vec<u64, usize>", false), "Vec<UInt64, UInt>");
        assert_eq!(swift_type_name("main::Stack<i64>", true), "main.Stack<Swift.Int>");
    }
}

/// `type(of: obj)` for a class reference: the dynamic class (`Puppy` for a `Puppy` in an
/// `[Animal]`), printed without its module (`debugPrint` shows `main.Puppy`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ClassMetatype(&'static str);

impl SwiftDescription for ClassMetatype {
    fn description(&self) -> String {
        match self.0.split_once('.') {
            Some((_, name)) => name.to_string(),
            None => self.0.to_string(),
        }
    }
    fn debugDescription(&self) -> String {
        self.0.to_string()
    }
}

/// `type(of: animal) == Dog.self`: the dynamic class is exactly `Dog`.
impl<T: crate::class::Class> PartialEq<Metatype<T>> for ClassMetatype {
    fn eq(&self, _: &Metatype<T>) -> bool {
        self.0 == T::NAME
    }
}
impl<T: crate::class::Class> PartialEq<ClassMetatype> for Metatype<T> {
    fn eq(&self, other: &ClassMetatype) -> bool {
        other.0 == T::NAME
    }
}

/// `type(of: obj)` with `obj` a class reference (`Rc<dyn Animal__Class>`, `Rc<Dog>`).
pub fn ts_object_type_of<T: ?Sized + crate::class::ClassObject>(x: &T) -> ClassMetatype {
    ClassMetatype(x.ts_class_name())
}

/// Any value's description, for a value of a type parameter that has no `SwiftDescription`
/// bound (a generic class's `description`, whose `Class::ts_description` cannot carry one):
/// its `SwiftDescription` when the instantiated type has one, else its type name.
#[doc(hidden)]
pub fn ts_describe_any<T: ?Sized>(v: &T) -> String {
    <T as DescribeAny>::ts_describe_any(v)
}

trait DescribeAny {
    fn ts_describe_any(&self) -> String;
}
impl<T: ?Sized> DescribeAny for T {
    default fn ts_describe_any(&self) -> String {
        crate::swift_type_name::<T>()
    }
}
impl<T: ?Sized + SwiftDescription> DescribeAny for T {
    fn ts_describe_any(&self) -> String {
        self.description()
    }
}

/// A class's conditional `CustomStringConvertible` (`extension Cache: CustomStringConvertible
/// where Value: …`): implemented for the instantiations that meet the predicates.
#[doc(hidden)]
pub trait TsConditionalDescription {
    fn ts_conditional_description(&self) -> String;
}

/// The object's `description` when its instantiation conforms (see [`TsConditionalDescription`]).
#[doc(hidden)]
pub fn ts_conditional_description<T: ?Sized>(v: &T) -> Option<String> {
    <T as ConditionalProbe>::ts_probe(v)
}

trait ConditionalProbe {
    fn ts_probe(&self) -> Option<String>;
}
impl<T: ?Sized> ConditionalProbe for T {
    default fn ts_probe(&self) -> Option<String> {
        None
    }
}
impl<T: ?Sized + TsConditionalDescription> ConditionalProbe for T {
    fn ts_probe(&self) -> Option<String> {
        Some(self.ts_conditional_description())
    }
}
