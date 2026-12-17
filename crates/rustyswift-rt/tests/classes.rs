//! Proof of `docs/design/classes.md`: each module below is a Swift class program
//! (`tests/run/*.swift`, quoted above the module) hand-lowered **exactly as
//! the design specifies**. Running it must print the program's `.out` file.
//!
//! Every class construct (storage structs, `Field` accessors, `init` phases, `alloc`,
//! `deinit`, weak/unowned, `===`, protocol conformances, closures capturing `self`) is
//! written out literally. Two mechanical expansions of the *existing* lowering are
//! abbreviated, and they expand to exactly what `lower/expr.rs` emits today:
//! * `ts_print!(a, b)` is the `print(a, b)` block: `{ let mut __p = String::new();
//!   __p.push_str(&(&::rustyswift_rt::Describe(&(a))).ts_describe()); __p.push_str(" "); …;
//!   ::std::println!("{}", __p); }`;
//! * `ts_str!["lit", (e), …]` is the string-interpolation block, with the same `push_str`
//!   calls and `__s` as its value.
//!
//! The lowering's `::std::println!` is written as a bare `println!` here, which a local
//! macro redirects into a per-thread buffer so the test can compare it with the `.out` file.
//! Non-class constructs (string `+`, `??`, `== nil`, ranges) follow DESIGN.md.

#![allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    dead_code,
    unused_parens,
    unused_mut,
    unused_braces,
    unused_variables,
    unused_assignments,
    clippy::all
)]

use std::cell::RefCell;

thread_local! {
    static OUT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Captures what the lowered program prints (see the module docs).
macro_rules! println {
    ($fmt:literal, $($arg:expr),*) => {
        crate::OUT.with(|o| {
            let mut o = o.borrow_mut();
            o.push_str(&format!($fmt, $($arg),*));
            o.push('\n');
        })
    };
}

macro_rules! ts_piece {
    ($s:ident, $lit:literal) => {
        $s.push_str($lit)
    };
    ($s:ident, $e:tt) => {
        $s.push_str(&(&::rustyswift_rt::Describe(&$e)).ts_describe())
    };
}

/// `"a \(x) b"` → `ts_str!["a ", (x), " b"]`.
macro_rules! ts_str {
    [$($piece:tt),*] => {{
        let mut __s = ::std::string::String::new();
        $( ts_piece!(__s, $piece); )*
        __s
    }};
}

/// `print(a, b)` → `ts_print!(a, b)`.
macro_rules! ts_print {
    ($first:expr $(, $rest:expr)*) => {{
        let mut __p = ::std::string::String::new();
        __p.push_str(&(&::rustyswift_rt::Describe(&($first))).ts_describe());
        $(
            __p.push_str(" ");
            __p.push_str(&(&::rustyswift_rt::Describe(&($rest))).ts_describe());
        )*
        println!("{}", __p);
    }};
}

fn take_output() -> String {
    OUT.with(|o| std::mem::take(&mut *o.borrow_mut()))
}

/// Runs a lowered program and compares its output with `tests/<dir>/<name>.out` (`tests/run/`
/// by default).
macro_rules! check_program {
    ($name:ident) => {
        check_program!($name, "run/")
    };
    ($name:ident, $dir:literal) => {{
        take_output();
        $name::main();
        let want = include_str!(concat!("../../../tests/", $dir, stringify!($name), ".out"));
        assert_eq!(take_output(), want, "output of {}", stringify!($name));
    }};
}

// ═════════════════════════════════════════════════════════════════════ linked_list
//
// final class Node {
//     let value: Int
//     var next: Node?
//     init(value: Int, next: Node?) {
//         self.value = value
//         self.next = next
//     }
// }
//
// final class LinkedList: CustomStringConvertible {
//     var head: Node? = nil
//     var count = 0
//     func push(_ value: Int) {
//         head = Node(value: value, next: head)
//         count += 1
//     }
//     func pop() -> Int? {
//         guard let node = head else { return nil }
//         head = node.next
//         count -= 1
//         return node.value
//     }
//     var description: String {
//         var parts: [String] = []
//         var cursor = head
//         while let node = cursor {
//             parts.append(String(node.value))
//             cursor = node.next
//         }
//         return "[" + parts.joined(separator: " -> ") + "]"
//     }
// }
//
// final class Stack<Element> {
//     var items: [Element] = []
//     func push(_ item: Element) { items.append(item) }
//     func pop() -> Element? { items.popLast() }
//     var isEmpty: Bool { items.isEmpty }
// }
//
// func run() {
//     let list = LinkedList()
//     for i in 1...4 {
//         list.push(i * 10)
//     }
//     print(list, list.count)
//     if let top = list.pop() {
//         print("popped \(top)")
//     }
//     print(list)
//     print(list.pop() ?? -1, list.count)
//
//     let words = Stack<String>()
//     words.push("a")
//     words.push("b")
//     print(words, words.pop() ?? "-", words.isEmpty)
//     let empty = LinkedList()
//     print(empty, empty.pop() == nil)
// }
//
// run()
mod linked_list {
    use rustyswift_rt::prelude::*;

    pub struct Node {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Node>,
        value: i64,
        next: ::rustyswift_rt::Field<::std::option::Option<::std::rc::Rc<Node>>>,
    }
    impl ::rustyswift_rt::Class for Node {
        const NAME: &'static str = "linked_list.Node";
    }
    impl Node {
        pub fn init__value_next(value: i64, next: ::std::option::Option<::std::rc::Rc<Node>>) -> ::std::rc::Rc<Self> {
            let __self_value: i64;
            let mut __self_next: ::std::option::Option<::std::rc::Rc<Node>>;
            __self_value = value;
            __self_next = next;
            ::rustyswift_rt::alloc(|__this| Self {
                __rustyswift_self: __this,
                value: __self_value,
                next: ::rustyswift_rt::Field::new(__self_next),
            })
        }
    }

    pub struct LinkedList {
        __rustyswift_self: ::rustyswift_rt::SelfRef<LinkedList>,
        head: ::rustyswift_rt::Field<::std::option::Option<::std::rc::Rc<Node>>>,
        count: ::rustyswift_rt::Field<i64>,
    }
    impl ::rustyswift_rt::Class for LinkedList {
        const NAME: &'static str = "linked_list.LinkedList";
        fn ts_description(&self) -> ::std::string::String {
            self.description()
        }
    }
    impl ::std::fmt::Display for LinkedList {
        fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
            f.write_str(&Self::description(self))
        }
    }
    impl LinkedList {
        pub fn init() -> ::std::rc::Rc<Self> {
            let mut __self_head: ::std::option::Option<::std::rc::Rc<Node>> = None;
            let mut __self_count: i64 = 0i64;
            ::rustyswift_rt::alloc(|__this| Self {
                __rustyswift_self: __this,
                head: ::rustyswift_rt::Field::new(__self_head),
                count: ::rustyswift_rt::Field::new(__self_count),
            })
        }

        pub fn push(&self, value: i64) {
            self.head.set("LinkedList.head", Some(Node::init__value_next(value, self.head.get("LinkedList.head"))));
            {
                let __rhs = 1i64;
                self.count.modify("LinkedList.count", |__p| *__p += __rhs)
            };
        }

        pub fn pop(&self) -> ::std::option::Option<i64> {
            let Some(node) = self.head.get("LinkedList.head") else { return None };
            self.head.set("LinkedList.head", node.next.get("Node.next"));
            {
                let __rhs = 1i64;
                self.count.modify("LinkedList.count", |__p| *__p -= __rhs)
            };
            return Some(::std::clone::Clone::clone(&node.value));
        }

        pub fn description(&self) -> ::std::string::String {
            let mut parts: Vec<::std::string::String> = Vec::new();
            let mut cursor = self.head.get("LinkedList.head");
            while let Some(node) = cursor {
                parts.ts_append(::std::string::ToString::to_string(&node.value));
                cursor = node.next.get("Node.next");
            }
            return ::std::string::String::from("[")
                + &parts.joined__separator(::std::string::String::from(" -> "))
                + &::std::string::String::from("]");
        }
    }

    pub struct Stack<Element: Clone + 'static> {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Stack<Element>>,
        items: ::rustyswift_rt::Field<Vec<Element>>,
    }
    impl<Element: Clone + 'static> ::rustyswift_rt::Class for Stack<Element> {
        const NAME: &'static str = "linked_list.Stack";
        fn ts_description(&self) -> ::std::string::String {
            ::std::string::String::from(Self::NAME) + "<" + &::rustyswift_rt::swift_type_name::<Element>() + ">"
        }
    }
    impl<Element: Clone + 'static> Stack<Element> {
        pub fn init() -> ::std::rc::Rc<Self> {
            let mut __self_items: Vec<Element> = Vec::new();
            ::rustyswift_rt::alloc(|__this| Self { __rustyswift_self: __this, items: ::rustyswift_rt::Field::new(__self_items) })
        }

        pub fn push(&self, item: Element) {
            {
                let __a0 = item;
                self.items.modify("Stack.items", |__p| __p.ts_append(__a0))
            };
        }

        pub fn pop(&self) -> ::std::option::Option<Element> {
            self.items.modify("Stack.items", |__p| __p.popLast())
        }

        pub fn isEmpty(&self) -> bool {
            self.items.read("Stack.items", |__p| __p.isEmpty())
        }
    }

    pub fn run() {
        let list = LinkedList::init();
        for i in 1i64..=4i64 {
            list.push(i * 10i64);
        }
        ts_print!(list, list.count.get("LinkedList.count"));
        if let Some(top) = list.pop() {
            ts_print!(ts_str!["popped ", (top)]);
        }
        ts_print!(list);
        ts_print!(list.pop().unwrap_or_else(|| -1i64), list.count.get("LinkedList.count"));

        let words = Stack::<::std::string::String>::init();
        words.push(::std::string::String::from("a"));
        words.push(::std::string::String::from("b"));
        ts_print!(words, words.pop().unwrap_or_else(|| ::std::string::String::from("-")), words.isEmpty());
        let empty = LinkedList::init();
        ts_print!(empty, empty.pop().is_none());
    }

    pub fn main() {
        run();
    }
}

#[test]
fn linked_list() {
    check_program!(linked_list);
}

// ═════════════════════════════════════════════════════════════════════ observer
//
// protocol TemperatureObserver: AnyObject {
//     func temperatureDidChange(to value: Int)
// }
//
// final class Thermostat {
//     weak var observer: (any TemperatureObserver)?
//     var temperature = 20
//     func update(_ value: Int) {
//         temperature = value
//         observer?.temperatureDidChange(to: value)
//     }
// }
//
// final class Screen: TemperatureObserver {
//     let name: String
//     var shown: [Int] = []
//     init(name: String) { self.name = name }
//     func temperatureDidChange(to value: Int) {
//         shown.append(value)
//         print("\(name) shows \(value)")
//     }
//     deinit { print("\(name) removed") }
// }
//
// func notify<T: TemperatureObserver>(_ observer: borrowing T, _ value: Int) {
//     observer.temperatureDidChange(to: value)
// }
//
// func run() {
//     let thermostat = Thermostat()
//     var screen: Screen? = Screen(name: "hall")
//     thermostat.observer = screen
//     thermostat.update(22)
//     thermostat.update(25)
//     notify(screen!, 30)
//     print(screen!.shown)
//     print(thermostat.observer === screen, thermostat.observer != nil)
//     screen = nil
//     print(thermostat.observer == nil)
//     thermostat.update(18)
//     print(thermostat.temperature)
// }
//
// run()
mod observer {
    use rustyswift_rt::prelude::*;

    pub trait TemperatureObserver: ::rustyswift_rt::ClassObject {
        fn temperatureDidChange__to(&self, value: i64);
    }
    // Generated once per class-constrained protocol: class references conform too, so
    // `T: TemperatureObserver` accepts a `Screen` (an `Rc<Screen>`).
    impl<__T: ?Sized + TemperatureObserver> TemperatureObserver for ::std::rc::Rc<__T> {
        fn temperatureDidChange__to(&self, value: i64) {
            (**self).temperatureDidChange__to(value)
        }
    }

    pub struct Thermostat {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Thermostat>,
        observer: ::rustyswift_rt::Field<::rustyswift_rt::WeakRef<dyn TemperatureObserver>>,
        temperature: ::rustyswift_rt::Field<i64>,
    }
    impl ::rustyswift_rt::Class for Thermostat {
        const NAME: &'static str = "observer.Thermostat";
    }
    impl Thermostat {
        pub fn init() -> ::std::rc::Rc<Self> {
            let mut __self_observer: ::rustyswift_rt::WeakRef<dyn TemperatureObserver> = ::rustyswift_rt::WeakRef::nil();
            let mut __self_temperature: i64 = 20i64;
            ::rustyswift_rt::alloc(|__this| Self {
                __rustyswift_self: __this,
                observer: ::rustyswift_rt::Field::new(__self_observer),
                temperature: ::rustyswift_rt::Field::new(__self_temperature),
            })
        }

        pub fn update(&self, value: i64) {
            self.temperature.set("Thermostat.temperature", value);
            match &(self.observer.load("Thermostat.observer")) {
                Some(__o) => Some(__o.temperatureDidChange__to(value)),
                None => None,
            };
        }
    }

    pub struct Screen {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Screen>,
        name: ::std::string::String,
        shown: ::rustyswift_rt::Field<Vec<i64>>,
    }
    impl ::rustyswift_rt::Class for Screen {
        const NAME: &'static str = "observer.Screen";
    }
    impl Screen {
        pub fn init__name(name: ::std::string::String) -> ::std::rc::Rc<Self> {
            let __self_name: ::std::string::String;
            let mut __self_shown: Vec<i64> = Vec::new();
            __self_name = name;
            ::rustyswift_rt::alloc(|__this| Self {
                __rustyswift_self: __this,
                name: __self_name,
                shown: ::rustyswift_rt::Field::new(__self_shown),
            })
        }

        pub fn temperatureDidChange__to(&self, value: i64) {
            {
                let __a0 = value;
                self.shown.modify("Screen.shown", |__p| __p.ts_append(__a0))
            };
            ts_print!(ts_str![(::std::clone::Clone::clone(&self.name)), " shows ", (value)]);
        }
    }
    // `class Screen: TemperatureObserver`: a class-constrained protocol is implemented on
    // the storage (so `Rc<Screen>` coerces to `Rc<dyn TemperatureObserver>`), forwarding
    // to the inherent methods.
    impl TemperatureObserver for Screen {
        fn temperatureDidChange__to(&self, value: i64) {
            Screen::temperatureDidChange__to(self, value)
        }
    }
    impl ::std::ops::Drop for Screen {
        fn drop(&mut self) {
            ts_print!(ts_str![(::std::clone::Clone::clone(&self.name)), " removed"]);
        }
    }

    pub fn notify<T: TemperatureObserver + Clone>(observer: &T, value: i64) {
        observer.temperatureDidChange__to(value)
    }

    pub fn run() {
        let thermostat = Thermostat::init();
        let mut screen: ::std::option::Option<::std::rc::Rc<Screen>> = Some(Screen::init__name(::std::string::String::from("hall")));
        thermostat.observer.set(
            "Thermostat.observer",
            ::rustyswift_rt::WeakRef::from_optional(
                ::rustyswift_rt::ts_strong(&screen).map(|__o| -> ::std::rc::Rc<dyn TemperatureObserver> { __o }),
            ),
        );
        thermostat.update(22i64);
        thermostat.update(25i64);
        notify(&(*screen.as_ref().unwrap()), 30i64);
        ts_print!((*screen.as_ref().unwrap()).shown.get("Screen.shown"));
        ts_print!(
            ::rustyswift_rt::ts_identical(&thermostat.observer.load("Thermostat.observer"), &screen),
            thermostat.observer.load("Thermostat.observer").is_some()
        );
        screen = None;
        ts_print!(thermostat.observer.load("Thermostat.observer").is_none());
        thermostat.update(18i64);
        ts_print!(thermostat.temperature.get("Thermostat.temperature"));
    }

    pub fn main() {
        run();
    }
}

#[test]
fn observer() {
    check_program!(observer);
}

// ═════════════════════════════════════════════════════════════════════ counter_closures
//
// final class Counter {
//     var value = 0
//     func increment(by step: Int) { value += step }
// }
//
// func makeIncrementer(_ counter: borrowing Counter, step: Int) -> () -> Void {
//     let shared = copy counter
//     return { shared.increment(by: step) }
// }
//
// func run() {
//     let counter = Counter()
//     var byOne = makeIncrementer(counter, step: 1)
//     var byTen = makeIncrementer(counter, step: 10)
//     byOne()
//     byTen()
//     byTen()
//     let addHundred = { counter.value += 100 }
//     addHundred()
//     print(counter.value)
//     for _ in 0..<3 { byOne() }
//     print(counter.value)
// }
//
// run()
mod counter_closures {
    use rustyswift_rt::prelude::*;

    pub struct Counter {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Counter>,
        value: ::rustyswift_rt::Field<i64>,
    }
    impl ::rustyswift_rt::Class for Counter {
        const NAME: &'static str = "counter_closures.Counter";
    }
    impl Counter {
        pub fn init() -> ::std::rc::Rc<Self> {
            let mut __self_value: i64 = 0i64;
            ::rustyswift_rt::alloc(|__this| Self { __rustyswift_self: __this, value: ::rustyswift_rt::Field::new(__self_value) })
        }

        pub fn increment__by(&self, step: i64) {
            {
                let __rhs = step;
                self.value.modify("Counter.value", |__p| *__p += __rhs)
            };
        }
    }

    pub fn makeIncrementer___step(counter: &::std::rc::Rc<Counter>, step: i64) -> impl FnMut() {
        let shared = ::std::clone::Clone::clone(&(*counter));
        return move || {
            shared.increment__by(step);
        };
    }

    pub fn run() {
        let counter = Counter::init();
        let mut byOne = makeIncrementer___step(&counter, 1i64);
        let mut byTen = makeIncrementer___step(&counter, 10i64);
        byOne();
        byTen();
        byTen();
        let addHundred = || {
            let __rhs = 100i64;
            counter.value.modify("Counter.value", |__p| *__p += __rhs)
        };
        addHundred();
        ts_print!(counter.value.get("Counter.value"));
        for _ in 0i64..3i64 {
            byOne();
        }
        ts_print!(counter.value.get("Counter.value"));
    }

    pub fn main() {
        run();
    }
}

#[test]
fn counter_closures() {
    check_program!(counter_closures);
}

// ═════════════════════════════════════════════════════════════════════ weak_self
//
// final class Button {
//     let title: String
//     var onTap: (() -> Void)? = nil
//     init(title: String) { self.title = title }
//     func tap() {
//         if let action = onTap { action() }
//     }
// }
//
// final class Panel {
//     let name: String
//     let button: Button
//     var taps = 0
//     init(name: String) {
//         self.name = name
//         self.button = Button(title: "OK")
//         button.onTap = { [weak self] in
//             guard let self else { return }
//             self.taps += 1
//             print("\(self.name) tapped \(self.taps)")
//         }
//     }
//     func makeReporter() -> () -> String {
//         return { [unowned self] in
//             "\(self.name): \(self.taps) taps"
//         }
//     }
//     deinit { print("panel \(name) deinit") }
// }
//
// func run() {
//     var panel: Panel? = Panel(name: "main")
//     panel!.button.tap()
//     panel!.button.tap()
//     var report = panel!.makeReporter()
//     print(report())
//     let button = panel!.button
//     panel = nil
//     button.tap()
//     print(button.title, button.onTap == nil)
// }
//
// run()
mod weak_self {
    use rustyswift_rt::prelude::*;

    pub struct Button {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Button>,
        title: ::std::string::String,
        // A function-typed class property is an `Rc<dyn Fn>`, so reading it is a cheap copy
        // and the call happens after the access ends.
        onTap: ::rustyswift_rt::Field<::std::option::Option<::std::rc::Rc<dyn Fn()>>>,
    }
    impl ::rustyswift_rt::Class for Button {
        const NAME: &'static str = "weak_self.Button";
    }
    impl Button {
        pub fn init__title(title: ::std::string::String) -> ::std::rc::Rc<Self> {
            let __self_title: ::std::string::String;
            let mut __self_onTap: ::std::option::Option<::std::rc::Rc<dyn Fn()>> = None;
            __self_title = title;
            ::rustyswift_rt::alloc(|__this| Self {
                __rustyswift_self: __this,
                title: __self_title,
                onTap: ::rustyswift_rt::Field::new(__self_onTap),
            })
        }

        pub fn tap(&self) {
            if let Some(action) = self.onTap.get("Button.onTap") {
                action();
            }
        }
    }

    pub struct Panel {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Panel>,
        name: ::std::string::String,
        button: ::std::rc::Rc<Button>,
        taps: ::rustyswift_rt::Field<i64>,
    }
    impl ::rustyswift_rt::Class for Panel {
        const NAME: &'static str = "weak_self.Panel";
    }
    impl Panel {
        pub fn init__name(name: ::std::string::String) -> ::std::rc::Rc<Self> {
            // phase 1: stored properties are locals
            let __self_name: ::std::string::String;
            let __self_button: ::std::rc::Rc<Button>;
            let mut __self_taps: i64 = 0i64;
            __self_name = name;
            __self_button = Button::init__title(::std::string::String::from("OK"));
            // every stored property is set: allocate; `self` is `__self_obj` from here on
            let __self_obj = ::rustyswift_rt::alloc(|__this| Self {
                __rustyswift_self: __this,
                name: __self_name,
                button: __self_button,
                taps: ::rustyswift_rt::Field::new(__self_taps),
            });
            // phase 2
            __self_obj.button.onTap.set(
                "Button.onTap",
                Some(::std::rc::Rc::new({
                    let __weak_self = __self_obj.__rustyswift_self.weak();
                    move || {
                        let Some(__self) = __weak_self.get() else { return };
                        {
                            let __rhs = 1i64;
                            __self.taps.modify("Panel.taps", |__p| *__p += __rhs)
                        };
                        ts_print!(ts_str![
                            (::std::clone::Clone::clone(&__self.name)),
                            " tapped ",
                            (__self.taps.get("Panel.taps"))
                        ]);
                    }
                })),
            );
            __self_obj
        }

        // `+ use<>`: the returned closure owns its captures and must not borrow `self`.
        pub fn makeReporter(&self) -> impl FnMut() -> ::std::string::String + use<> {
            return {
                let __unowned_self = self.__rustyswift_self.unowned();
                move || {
                    ts_str![
                        (::std::clone::Clone::clone(&__unowned_self.get().name)),
                        ": ",
                        (__unowned_self.get().taps.get("Panel.taps")),
                        " taps"
                    ]
                }
            };
        }
    }
    impl ::std::ops::Drop for Panel {
        fn drop(&mut self) {
            ts_print!(ts_str!["panel ", (::std::clone::Clone::clone(&self.name)), " deinit"]);
        }
    }

    pub fn run() {
        let mut panel: ::std::option::Option<::std::rc::Rc<Panel>> = Some(Panel::init__name(::std::string::String::from("main")));
        (*panel.as_ref().unwrap()).button.tap();
        (*panel.as_ref().unwrap()).button.tap();
        let mut report = (*panel.as_ref().unwrap()).makeReporter();
        ts_print!(report());
        let button = ::std::clone::Clone::clone(&(*panel.as_ref().unwrap()).button);
        panel = None;
        button.tap();
        ts_print!(::std::clone::Clone::clone(&button.title), button.onTap.get("Button.onTap").is_none());
    }

    pub fn main() {
        run();
    }
}

#[test]
fn weak_self() {
    check_program!(weak_self);
}

// ═════════════════════════════════════════════════════════════════════ tree
//
// final class TreeNode {
//     let name: String
//     weak var parent: TreeNode?
//     var children: [TreeNode] = []
//     init(name: String) { self.name = name }
//     func add(_ child: TreeNode) {
//         child.parent = self
//         children.append(child)
//     }
//     var path: String {
//         if let parent = parent { return parent.path + "/" + name }
//         return name
//     }
//     var depth: Int {
//         var d = 0
//         var cursor = parent
//         while let node = cursor {
//             d += 1
//             cursor = node.parent
//         }
//         return d
//     }
//     deinit { print("drop \(name)") }
// }
//
// func run() {
//     let root = TreeNode(name: "root")
//     let usr = TreeNode(name: "usr")
//     let bin = TreeNode(name: "bin")
//     root.add(copy usr)
//     usr.add(copy bin)
//     root.add(TreeNode(name: "etc"))
//     print(bin.path, bin.depth)
//     print(root.children.count, usr.children.count)
//     print(usr.parent === root, root.parent == nil)
// }
//
// run()
// print("done")
mod tree {
    use rustyswift_rt::prelude::*;

    pub struct TreeNode {
        __rustyswift_self: ::rustyswift_rt::SelfRef<TreeNode>,
        name: ::std::string::String,
        parent: ::rustyswift_rt::Field<::rustyswift_rt::WeakRef<TreeNode>>,
        children: ::rustyswift_rt::Field<Vec<::std::rc::Rc<TreeNode>>>,
    }
    impl ::rustyswift_rt::Class for TreeNode {
        const NAME: &'static str = "tree.TreeNode";
    }
    impl TreeNode {
        pub fn init__name(name: ::std::string::String) -> ::std::rc::Rc<Self> {
            let __self_name: ::std::string::String;
            let mut __self_parent: ::rustyswift_rt::WeakRef<TreeNode> = ::rustyswift_rt::WeakRef::nil();
            let mut __self_children: Vec<::std::rc::Rc<TreeNode>> = Vec::new();
            __self_name = name;
            ::rustyswift_rt::alloc(|__this| Self {
                __rustyswift_self: __this,
                name: __self_name,
                parent: ::rustyswift_rt::Field::new(__self_parent),
                children: ::rustyswift_rt::Field::new(__self_children),
            })
        }

        pub fn add(&self, child: ::std::rc::Rc<TreeNode>) {
            // a weak store of `self` needs no strong reference
            child.parent.set("TreeNode.parent", self.__rustyswift_self.weak());
            {
                let __a0 = child;
                self.children.modify("TreeNode.children", |__p| __p.ts_append(__a0))
            };
        }

        pub fn path(&self) -> ::std::string::String {
            if let Some(parent) = self.parent.load("TreeNode.parent") {
                return parent.path() + "/" + &::std::clone::Clone::clone(&self.name);
            }
            return ::std::clone::Clone::clone(&self.name);
        }

        pub fn depth(&self) -> i64 {
            let mut d = 0i64;
            let mut cursor = self.parent.load("TreeNode.parent");
            while let Some(node) = cursor {
                d += 1i64;
                cursor = node.parent.load("TreeNode.parent");
            }
            return d;
        }
    }
    impl ::std::ops::Drop for TreeNode {
        fn drop(&mut self) {
            ts_print!(ts_str!["drop ", (::std::clone::Clone::clone(&self.name))]);
        }
    }

    pub fn run() {
        let root = TreeNode::init__name(::std::string::String::from("root"));
        let usr = TreeNode::init__name(::std::string::String::from("usr"));
        let bin = TreeNode::init__name(::std::string::String::from("bin"));
        root.add(::std::clone::Clone::clone(&usr));
        usr.add(::std::clone::Clone::clone(&bin));
        root.add(TreeNode::init__name(::std::string::String::from("etc")));
        ts_print!(bin.path(), bin.depth());
        ts_print!(
            root.children.read("TreeNode.children", |__p| __p.ts_count()),
            usr.children.read("TreeNode.children", |__p| __p.ts_count())
        );
        ts_print!(
            ::rustyswift_rt::ts_identical(&usr.parent.load("TreeNode.parent"), &root),
            root.parent.load("TreeNode.parent").is_none()
        );
    }

    pub fn main() {
        run();
        ts_print!(::std::string::String::from("done"));
    }
}

#[test]
fn tree() {
    check_program!(tree);
}

// ═════════════════════════════════════════════════════════════════════ bank_account
//
// final class Account {
//     let owner: String
//     var balance: Int
//     var history: [Int] = []
//     init(owner: String, balance: Int) {
//         self.owner = owner
//         self.balance = balance
//     }
//     func deposit(_ amount: Int) {
//         balance += amount
//         history.append(amount)
//     }
//     func withdraw(_ amount: Int) -> Bool {
//         guard amount <= balance else { return false }
//         balance -= amount
//         history.append(-amount)
//         return true
//     }
// }
//
// func transfer(_ amount: Int, from source: borrowing Account, to target: borrowing Account) -> Bool {
//     guard source.withdraw(amount) else { return false }
//     target.deposit(amount)
//     return true
// }
//
// func run() {
//     let alice = Account(owner: "Alice", balance: 100)
//     let joint = copy alice
//     let bob = Account(owner: "Bob", balance: 20)
//     joint.deposit(50)
//     print(alice.balance, joint.balance)
//     print(transfer(120, from: alice, to: bob))
//     print(transfer(500, from: joint, to: bob))
//     print(alice.balance, bob.balance, alice.history)
//     print(alice === joint, alice === bob, alice !== bob)
//     print(ObjectIdentifier(alice) == ObjectIdentifier(joint))
//     print(transfer(10, from: alice, to: joint), joint.balance, joint.history)
//     print(bob)
// }
//
// run()
mod bank_account {
    use rustyswift_rt::prelude::*;

    pub struct Account {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Account>,
        owner: ::std::string::String,
        balance: ::rustyswift_rt::Field<i64>,
        history: ::rustyswift_rt::Field<Vec<i64>>,
    }
    impl ::rustyswift_rt::Class for Account {
        const NAME: &'static str = "bank_account.Account";
    }
    impl Account {
        pub fn init__owner_balance(owner: ::std::string::String, balance: i64) -> ::std::rc::Rc<Self> {
            let __self_owner: ::std::string::String;
            let mut __self_balance: i64;
            let mut __self_history: Vec<i64> = Vec::new();
            __self_owner = owner;
            __self_balance = balance;
            ::rustyswift_rt::alloc(|__this| Self {
                __rustyswift_self: __this,
                owner: __self_owner,
                balance: ::rustyswift_rt::Field::new(__self_balance),
                history: ::rustyswift_rt::Field::new(__self_history),
            })
        }

        pub fn deposit(&self, amount: i64) {
            {
                let __rhs = amount;
                self.balance.modify("Account.balance", |__p| *__p += __rhs)
            };
            {
                let __a0 = amount;
                self.history.modify("Account.history", |__p| __p.ts_append(__a0))
            };
        }

        pub fn withdraw(&self, amount: i64) -> bool {
            if !(amount <= self.balance.get("Account.balance")) {
                return false;
            }
            {
                let __rhs = amount;
                self.balance.modify("Account.balance", |__p| *__p -= __rhs)
            };
            {
                let __a0 = -amount;
                self.history.modify("Account.history", |__p| __p.ts_append(__a0))
            };
            return true;
        }
    }

    pub fn transfer___from_to(amount: i64, source: &::std::rc::Rc<Account>, target: &::std::rc::Rc<Account>) -> bool {
        if !((*source).withdraw(amount)) {
            return false;
        }
        (*target).deposit(amount);
        return true;
    }

    pub fn run() {
        let alice = Account::init__owner_balance(::std::string::String::from("Alice"), 100i64);
        let joint = ::std::clone::Clone::clone(&alice);
        let bob = Account::init__owner_balance(::std::string::String::from("Bob"), 20i64);
        joint.deposit(50i64);
        ts_print!(alice.balance.get("Account.balance"), joint.balance.get("Account.balance"));
        ts_print!(transfer___from_to(120i64, &alice, &bob));
        ts_print!(transfer___from_to(500i64, &joint, &bob));
        ts_print!(
            alice.balance.get("Account.balance"),
            bob.balance.get("Account.balance"),
            alice.history.get("Account.history")
        );
        ts_print!(
            ::rustyswift_rt::ts_identical(&alice, &joint),
            ::rustyswift_rt::ts_identical(&alice, &bob),
            !::rustyswift_rt::ts_identical(&alice, &bob)
        );
        ts_print!(
            ::rustyswift_rt::Cmp(&::rustyswift_rt::ObjectIdentifier::new(&alice), &::rustyswift_rt::ObjectIdentifier::new(&joint))
                .ts_eq()
        );
        ts_print!(
            transfer___from_to(10i64, &alice, &joint),
            joint.balance.get("Account.balance"),
            joint.history.get("Account.history")
        );
        ts_print!(bob);
    }

    pub fn main() {
        run();
    }
}

#[test]
fn bank_account() {
    check_program!(bank_account);
}

// ═════════════════════════════════════════════════════════════════════ shapes
//
// protocol Shape: AnyObject {
//     var name: String { get }
//     func area() -> Double
// }
// extension Shape {
//     func describe() -> String { "\(name) with area \(area())" }
// }
// final class Circle: Shape {
//     let radius: Double
//     init(radius: Double) { self.radius = radius }
//     var name: String { "circle" }
//     func area() -> Double { 3.0 * radius * radius }
// }
// final class Square: Shape {
//     var side: Double
//     init(side: Double) { self.side = side }
//     var name: String { "square" }
//     func area() -> Double { side * side }
// }
// func totalArea(_ shapes: borrowing [any Shape]) -> Double {
//     shapes.reduce(0.0) { $0 + $1.area() }
// }
// func run() {
//     let square = Square(side: 2.0)
//     let shapes: [any Shape] = [Circle(radius: 1.0), copy square]
//     print(shapes.map { $0.describe() })
//     square.side = 3.0
//     print(totalArea(shapes))
//     print(shapes[1] === square, shapes[0] === square)
//     if let sq = shapes[1] as? Square {
//         print("a square with side \(sq.side)")
//     }
//     print(shapes[0] is Square, shapes[0])
// }
// run()
mod shapes {
    use rustyswift_rt::prelude::*;

    pub trait Shape: ::rustyswift_rt::ClassObject {
        fn name(&self) -> ::std::string::String;
        fn area(&self) -> f64;
        fn describe(&self) -> ::std::string::String {
            ts_str![(self.name()), " with area ", (self.area())]
        }
    }
    impl<__T: ?Sized + Shape> Shape for ::std::rc::Rc<__T> {
        fn name(&self) -> ::std::string::String {
            (**self).name()
        }
        fn area(&self) -> f64 {
            (**self).area()
        }
    }

    pub struct Circle {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Circle>,
        radius: f64,
    }
    impl ::rustyswift_rt::Class for Circle {
        const NAME: &'static str = "shapes.Circle";
    }
    impl Circle {
        pub fn init__radius(radius: f64) -> ::std::rc::Rc<Self> {
            let __self_radius: f64;
            __self_radius = radius;
            ::rustyswift_rt::alloc(|__this| Self { __rustyswift_self: __this, radius: __self_radius })
        }
        pub fn name(&self) -> ::std::string::String {
            ::std::string::String::from("circle")
        }
        pub fn area(&self) -> f64 {
            3.0f64 * ::std::clone::Clone::clone(&self.radius) * ::std::clone::Clone::clone(&self.radius)
        }
    }
    impl Shape for Circle {
        fn name(&self) -> ::std::string::String {
            Circle::name(self)
        }
        fn area(&self) -> f64 {
            Circle::area(self)
        }
    }

    pub struct Square {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Square>,
        side: ::rustyswift_rt::Field<f64>,
    }
    impl ::rustyswift_rt::Class for Square {
        const NAME: &'static str = "shapes.Square";
    }
    impl Square {
        pub fn init__side(side: f64) -> ::std::rc::Rc<Self> {
            let mut __self_side: f64;
            __self_side = side;
            ::rustyswift_rt::alloc(|__this| Self { __rustyswift_self: __this, side: ::rustyswift_rt::Field::new(__self_side) })
        }
        pub fn name(&self) -> ::std::string::String {
            ::std::string::String::from("square")
        }
        pub fn area(&self) -> f64 {
            self.side.get("Square.side") * self.side.get("Square.side")
        }
    }
    impl Shape for Square {
        fn name(&self) -> ::std::string::String {
            Square::name(self)
        }
        fn area(&self) -> f64 {
            Square::area(self)
        }
    }

    pub fn totalArea(shapes: &Vec<::std::rc::Rc<dyn Shape>>) -> f64 {
        (*shapes).ts_reduce(0.0f64, |__0, __1| __0 + __1.area())
    }

    pub fn run() {
        let square = Square::init__side(2.0f64);
        let shapes: Vec<::std::rc::Rc<dyn Shape>> = vec![
            (Circle::init__radius(1.0f64)) as ::std::rc::Rc<dyn Shape>,
            (::std::clone::Clone::clone(&square)) as ::std::rc::Rc<dyn Shape>,
        ];
        ts_print!(shapes.ts_map(|__0| __0.describe()));
        square.side.set("Square.side", 3.0f64);
        ts_print!(totalArea(&shapes));
        ts_print!(
            ::rustyswift_rt::ts_identical(&*::rustyswift_rt::Subscript::ts_at(&shapes, 1i64), &square),
            ::rustyswift_rt::ts_identical(&*::rustyswift_rt::Subscript::ts_at(&shapes, 0i64), &square)
        );
        if let Some(sq) = ::rustyswift_rt::ts_downcast::<Square, _>(&*::rustyswift_rt::Subscript::ts_at(&shapes, 1i64)) {
            ts_print!(ts_str!["a square with side ", (sq.side.get("Square.side"))]);
        }
        ts_print!(
            ::rustyswift_rt::ts_downcast::<Square, _>(&*::rustyswift_rt::Subscript::ts_at(&shapes, 0i64)).is_some(),
            *::rustyswift_rt::Subscript::ts_at(&shapes, 0i64)
        );
    }

    pub fn main() {
        run();
    }
}

#[test]
fn shapes() {
    check_program!(shapes);
}

// ═════════════════════════════════════════════════════════════════════ lifetimes
//
// final class Person {
//     let name: String
//     var apartment: Apartment?
//     init(name: String) {
//         self.name = name
//         print("\(name) is being initialized")
//     }
//     deinit { print("\(name) is being deinitialized") }
// }
// final class Apartment {
//     let unit: String
//     var tenant: Person?
//     init(unit: String) { self.unit = unit }
//     deinit { print("Apartment \(unit) is being deinitialized") }
// }
// final class Customer {
//     let name: String
//     var card: CreditCard?
//     init(name: String) { self.name = name }
//     deinit { print("\(name) is being deinitialized") }
// }
// final class CreditCard {
//     let number: Int
//     unowned let customer: Customer
//     init(number: Int, customer: Customer) {
//         self.number = number
//         self.customer = customer
//     }
//     deinit { print("Card #\(number) is being deinitialized") }
// }
// func strongCycle() {
//     let john = Person(name: "John")
//     let unit4A = Apartment(unit: "4A")
//     john.apartment = copy unit4A
//     unit4A.tenant = copy john
//     print("\(john.name) lives in \(john.apartment!.unit)")
// }
// func unownedReference() {
//     let jane = Customer(name: "Jane")
//     jane.card = CreditCard(number: 1234_5678_9012_3456, customer: copy jane)
//     print("\(jane.card!.customer.name) holds card #\(jane.card!.number)")
// }
// func run() {
//     var temporary: Person? = Person(name: "Temp")
//     temporary = nil
//     print("after temporary")
//     strongCycle()
//     print("after strongCycle: John and 4A leaked")
//     unownedReference()
//     print("done")
// }
// run()
mod lifetimes {
    use rustyswift_rt::prelude::*;

    pub struct Person {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Person>,
        name: ::std::string::String,
        apartment: ::rustyswift_rt::Field<::std::option::Option<::std::rc::Rc<Apartment>>>,
    }
    impl ::rustyswift_rt::Class for Person {
        const NAME: &'static str = "lifetimes.Person";
    }
    impl Person {
        pub fn init__name(name: ::std::string::String) -> ::std::rc::Rc<Self> {
            let __self_name: ::std::string::String;
            let mut __self_apartment: ::std::option::Option<::std::rc::Rc<Apartment>> = None;
            __self_name = name;
            // reads of an assigned property stay in phase 1
            ts_print!(ts_str![(::std::clone::Clone::clone(&__self_name)), " is being initialized"]);
            ::rustyswift_rt::alloc(|__this| Self {
                __rustyswift_self: __this,
                name: __self_name,
                apartment: ::rustyswift_rt::Field::new(__self_apartment),
            })
        }
    }
    impl ::std::ops::Drop for Person {
        fn drop(&mut self) {
            ts_print!(ts_str![(::std::clone::Clone::clone(&self.name)), " is being deinitialized"]);
        }
    }

    pub struct Apartment {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Apartment>,
        unit: ::std::string::String,
        tenant: ::rustyswift_rt::Field<::std::option::Option<::std::rc::Rc<Person>>>,
    }
    impl ::rustyswift_rt::Class for Apartment {
        const NAME: &'static str = "lifetimes.Apartment";
    }
    impl Apartment {
        pub fn init__unit(unit: ::std::string::String) -> ::std::rc::Rc<Self> {
            let __self_unit: ::std::string::String;
            let mut __self_tenant: ::std::option::Option<::std::rc::Rc<Person>> = None;
            __self_unit = unit;
            ::rustyswift_rt::alloc(|__this| Self {
                __rustyswift_self: __this,
                unit: __self_unit,
                tenant: ::rustyswift_rt::Field::new(__self_tenant),
            })
        }
    }
    impl ::std::ops::Drop for Apartment {
        fn drop(&mut self) {
            ts_print!(ts_str!["Apartment ", (::std::clone::Clone::clone(&self.unit)), " is being deinitialized"]);
        }
    }

    pub struct Customer {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Customer>,
        name: ::std::string::String,
        card: ::rustyswift_rt::Field<::std::option::Option<::std::rc::Rc<CreditCard>>>,
    }
    impl ::rustyswift_rt::Class for Customer {
        const NAME: &'static str = "lifetimes.Customer";
    }
    impl Customer {
        pub fn init__name(name: ::std::string::String) -> ::std::rc::Rc<Self> {
            let __self_name: ::std::string::String;
            let mut __self_card: ::std::option::Option<::std::rc::Rc<CreditCard>> = None;
            __self_name = name;
            ::rustyswift_rt::alloc(|__this| Self {
                __rustyswift_self: __this,
                name: __self_name,
                card: ::rustyswift_rt::Field::new(__self_card),
            })
        }
    }
    impl ::std::ops::Drop for Customer {
        fn drop(&mut self) {
            ts_print!(ts_str![(::std::clone::Clone::clone(&self.name)), " is being deinitialized"]);
        }
    }

    pub struct CreditCard {
        __rustyswift_self: ::rustyswift_rt::SelfRef<CreditCard>,
        number: i64,
        customer: ::rustyswift_rt::Unowned<Customer>,
    }
    impl ::rustyswift_rt::Class for CreditCard {
        const NAME: &'static str = "lifetimes.CreditCard";
    }
    impl CreditCard {
        pub fn init__number_customer(number: i64, customer: ::std::rc::Rc<Customer>) -> ::std::rc::Rc<Self> {
            let __self_number: i64;
            let __self_customer: ::rustyswift_rt::Unowned<Customer>;
            __self_number = number;
            __self_customer = ::rustyswift_rt::Unowned::from(customer);
            ::rustyswift_rt::alloc(|__this| Self { __rustyswift_self: __this, number: __self_number, customer: __self_customer })
        }
    }
    impl ::std::ops::Drop for CreditCard {
        fn drop(&mut self) {
            ts_print!(ts_str!["Card #", (::std::clone::Clone::clone(&self.number)), " is being deinitialized"]);
        }
    }

    pub fn strongCycle() {
        let john = Person::init__name(::std::string::String::from("John"));
        let unit4A = Apartment::init__unit(::std::string::String::from("4A"));
        john.apartment.set("Person.apartment", Some(::std::clone::Clone::clone(&unit4A)));
        unit4A.tenant.set("Apartment.tenant", Some(::std::clone::Clone::clone(&john)));
        ts_print!(ts_str![
            (::std::clone::Clone::clone(&john.name)),
            " lives in ",
            (::std::clone::Clone::clone(&john.apartment.get("Person.apartment").unwrap().unit))
        ]);
    }

    pub fn unownedReference() {
        let jane = Customer::init__name(::std::string::String::from("Jane"));
        jane.card.set(
            "Customer.card",
            Some(CreditCard::init__number_customer(1234_5678_9012_3456i64, ::std::clone::Clone::clone(&jane))),
        );
        ts_print!(ts_str![
            (::std::clone::Clone::clone(&jane.card.get("Customer.card").unwrap().customer.get().name)),
            " holds card #",
            (::std::clone::Clone::clone(&jane.card.get("Customer.card").unwrap().number))
        ]);
    }

    pub fn run() {
        let mut temporary: ::std::option::Option<::std::rc::Rc<Person>> = Some(Person::init__name(::std::string::String::from("Temp")));
        temporary = None;
        ts_print!(::std::string::String::from("after temporary"));
        strongCycle();
        ts_print!(::std::string::String::from("after strongCycle: John and 4A leaked"));
        unownedReference();
        ts_print!(::std::string::String::from("done"));
    }

    pub fn main() {
        run();
    }
}

#[test]
fn lifetimes() {
    check_program!(lifetimes);
}

// ═════════════════════════════════════════════════════════════════════ exclusivity
//
// // trap: Simultaneous accesses to Counter.value
// final class Counter {
//     var value = 0
//     func bump(_ other: inout Int) {
//         other += 1
//         value += 1
//     }
// }
// func run() {
//     let counter = Counter()
//     var local = 0
//     counter.bump(&local)
//     print(counter.value, local)
//     counter.bump(&counter.value)
//     print("unreachable")
// }
// run()
mod exclusivity {
    use rustyswift_rt::prelude::*;

    pub struct Counter {
        __rustyswift_self: ::rustyswift_rt::SelfRef<Counter>,
        value: ::rustyswift_rt::Field<i64>,
    }
    impl ::rustyswift_rt::Class for Counter {
        const NAME: &'static str = "exclusivity.Counter";
    }
    impl Counter {
        pub fn init() -> ::std::rc::Rc<Self> {
            let mut __self_value: i64 = 0i64;
            ::rustyswift_rt::alloc(|__this| Self { __rustyswift_self: __this, value: ::rustyswift_rt::Field::new(__self_value) })
        }

        pub fn bump(&self, other: &mut i64) {
            (*other) += 1i64;
            {
                let __rhs = 1i64;
                self.value.modify("Counter.value", |__p| *__p += __rhs)
            };
        }
    }

    pub fn run() {
        let counter = Counter::init();
        let mut local = 0i64;
        counter.bump(&mut local);
        ts_print!(counter.value.get("Counter.value"), local);
        // `&counter.value` as an inout argument: a modify access for the whole call
        counter.value.modify("Counter.value", |__p| counter.bump(__p));
        ts_print!(::std::string::String::from("unreachable"));
    }

    pub fn main() {
        run();
    }
}

#[test]
fn exclusivity() {
    take_output();
    let result = std::panic::catch_unwind(exclusivity::main);
    let err = result.expect_err("overlapping accesses must trap");
    let msg = err.downcast_ref::<String>().cloned().unwrap_or_default();
    assert_eq!(
        msg,
        "Simultaneous accesses to Counter.value, but modification requires exclusive access. \
         Previous access (a modification), current access (a modification). Fatal access conflict detected."
    );
    assert_eq!(take_output(), include_str!("../../../tests/run/exclusivity.out"));
}

// ═════════════════════════════════════════════════════════════════════ runtime details

mod runtime {
    use std::rc::Rc;

    use rustyswift_rt::prelude::*;
    use rustyswift_rt::{Class, ClassObject, Field, ObjectIdentifier, SelfRef, Unowned, WeakRef};

    pub struct Probe {
        pub __rustyswift_self: SelfRef<Probe>,
        pub value: Field<i64>,
        pub label: Field<String>,
    }
    impl Class for Probe {
        const NAME: &'static str = "main.Probe";
    }
    pub fn probe() -> Rc<Probe> {
        rustyswift_rt::alloc(|__this| Probe { __rustyswift_self: __this, value: Field::new(1), label: Field::new("x".into()) })
    }

    fn panic_message(f: impl FnOnce()) -> String {
        let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).expect_err("expected a trap");
        err.downcast_ref::<String>().cloned().or_else(|| err.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
    }

    #[test]
    fn read_during_modify_traps() {
        let p = probe();
        let msg = panic_message(move || {
            p.value.modify("Probe.value", |_| p.value.get("Probe.value"));
        });
        assert!(msg.starts_with("Simultaneous accesses to Probe.value"), "{msg}");
        assert!(msg.contains("Previous access (a modification), current access (a read)"), "{msg}");
    }

    #[test]
    fn modify_during_read_traps() {
        let p = probe();
        let msg = panic_message(move || {
            p.value.read("Probe.value", |_| p.value.set("Probe.value", 2));
        });
        assert!(msg.contains("Previous access (a read), current access (a modification)"), "{msg}");
    }

    #[test]
    fn different_properties_do_not_conflict() {
        let p = probe();
        p.value.modify("Probe.value", |v| {
            *v += 1;
            p.label.set("Probe.label", format!("{}", p.label.get("Probe.label").len()));
        });
        p.value.read("Probe.value", |a| p.value.read("Probe.value", |b| assert_eq!(a, b)));
        assert_eq!(p.value.get("Probe.value"), 2);
        assert_eq!(p.label.get("Probe.label"), "1");
    }

    #[test]
    fn identity_and_description() {
        let a = probe();
        let b = Rc::clone(&a);
        let c = probe();
        assert!(rustyswift_rt::ts_identical(&a, &b));
        assert!(!rustyswift_rt::ts_identical(&a, &c));
        assert!(rustyswift_rt::ts_identical(&None::<Rc<Probe>>, &None::<Rc<Probe>>));
        assert!(!rustyswift_rt::ts_identical(&Some(Rc::clone(&a)), &None::<Rc<Probe>>));
        assert!(rustyswift_rt::ts_identical(&a.__rustyswift_self, &b));
        assert_eq!(ObjectIdentifier::new(&a), ObjectIdentifier::new(&b));
        assert_eq!(ObjectIdentifier::new(&a), a.__rustyswift_self.id());
        let any: Rc<dyn ClassObject> = Rc::clone(&a) as Rc<dyn ClassObject>;
        assert!(rustyswift_rt::ts_identical(&any, &a));
        assert_eq!((&rustyswift_rt::Describe(&a)).ts_describe(), "main.Probe");
        assert_eq!((&rustyswift_rt::Describe(&any)).ts_describe(), "main.Probe");
        assert_eq!((&rustyswift_rt::Describe(&Some(Rc::clone(&a)))).ts_describe(), "Optional(main.Probe)");
        assert_eq!((&rustyswift_rt::Describe(&vec![Rc::clone(&a)])).ts_describe(), "[main.Probe]");
        assert!(rustyswift_rt::ts_downcast::<Probe, _>(&any).is_some());
        let oid = (&rustyswift_rt::Describe(&ObjectIdentifier::new(&a))).ts_describe();
        assert!(oid.starts_with("ObjectIdentifier(0x") && oid.len() == "ObjectIdentifier(0x)".len() + 16, "{oid}");
    }

    #[test]
    fn weak_and_unowned() {
        let a = probe();
        let w: WeakRef<Probe> = WeakRef::from(&a);
        let u: Unowned<Probe> = Unowned::from(&a);
        assert!(w.get().is_some());
        assert_eq!(u.get().value.get("Probe.value"), 1);
        assert_eq!((&rustyswift_rt::Describe(&w)).ts_describe(), "Optional(main.Probe)");
        drop(a);
        assert!(w.get().is_none());
        assert_eq!((&rustyswift_rt::Describe(&w)).ts_describe(), "nil");
        let msg = panic_message(move || {
            u.get();
        });
        assert!(msg.starts_with("Fatal error: Attempted to read an unowned reference but object 0x"), "{msg}");
        assert!(msg.ends_with("was already deallocated"), "{msg}");
        assert!(WeakRef::<dyn ClassObject>::nil().get().is_none());
    }

    pub struct Escapee {
        __rustyswift_self: SelfRef<Escapee>,
    }
    impl Class for Escapee {
        const NAME: &'static str = "main.Escapee";
    }
    impl Drop for Escapee {
        fn drop(&mut self) {
            // `deinit { keep(self) }`
            let _ = self.__rustyswift_self.get();
        }
    }

    #[test]
    fn self_escaping_deinit_traps() {
        let msg = panic_message(|| {
            drop(rustyswift_rt::alloc(|__this| Escapee { __rustyswift_self: __this }));
        });
        assert!(msg.starts_with("Fatal error: `self` escaped from `deinit`"), "{msg}");
    }

    #[test]
    fn old_value_is_released_after_the_access() {
        // deinit of the replaced value reads the same property: no conflict
        thread_local!(static SEEN: std::cell::Cell<i64> = const { std::cell::Cell::new(-1) });
        pub struct Holder {
            __rustyswift_self: SelfRef<Holder>,
            other: Field<Option<Rc<Watch>>>,
            n: Field<i64>,
        }
        impl Class for Holder {
            const NAME: &'static str = "main.Holder";
        }
        pub struct Watch {
            __rustyswift_self: SelfRef<Watch>,
            owner: WeakRef<Holder>,
        }
        impl Class for Watch {
            const NAME: &'static str = "main.Watch";
        }
        impl Drop for Watch {
            fn drop(&mut self) {
                if let Some(h) = self.owner.get() {
                    let present = h.other.get("Holder.other").is_some();
                    SEEN.with(|s| s.set(h.n.get("Holder.n") + present as i64));
                }
            }
        }
        let h = rustyswift_rt::alloc(|__this| Holder { __rustyswift_self: __this, other: Field::new(None), n: Field::new(41) });
        let w = rustyswift_rt::alloc(|__this| Watch { __rustyswift_self: __this, owner: WeakRef::from(&h) });
        h.other.set("Holder.other", Some(w));
        h.other.set("Holder.other", None);
        assert_eq!(SEEN.with(|s| s.get()), 41);
    }

    // final class Ticker {
    //     var ticks = 0
    //     func tick() { ticks += 1; if ticks < 3 { tick() } }    // re-enters the same object
    //     func run() { tick(); ticks += 10 }
    // }
    pub struct Ticker {
        __rustyswift_self: SelfRef<Ticker>,
        ticks: Field<i64>,
    }
    impl Class for Ticker {
        const NAME: &'static str = "main.Ticker";
    }
    impl Ticker {
        fn tick(&self) {
            {
                let __rhs = 1i64;
                self.ticks.modify("Ticker.ticks", |__p| *__p += __rhs)
            };
            if self.ticks.get("Ticker.ticks") < 3 {
                self.tick();
            }
        }
        fn run(&self) {
            self.tick();
            {
                let __rhs = 10i64;
                self.ticks.modify("Ticker.ticks", |__p| *__p += __rhs)
            };
        }
    }

    #[test]
    fn methods_hold_no_borrow() {
        let t = rustyswift_rt::alloc(|__this| Ticker { __rustyswift_self: __this, ticks: Field::new(0) });
        t.run();
        assert_eq!(t.ticks.get("Ticker.ticks"), 13);
    }

    // final class WeakBox<T: AnyObject> { weak var value: T?; init(_ v: T) { value = v } }
    pub struct WeakBox<T: rustyswift_rt::AnyObject> {
        __rustyswift_self: SelfRef<WeakBox<T>>,
        value: Field<<T as rustyswift_rt::AnyObject>::Weak>,
    }
    impl<T: rustyswift_rt::AnyObject> Class for WeakBox<T> {
        const NAME: &'static str = "main.WeakBox";
    }
    impl<T: rustyswift_rt::AnyObject> WeakBox<T> {
        fn init(v: T) -> Rc<Self> {
            let mut __self_value: <T as rustyswift_rt::AnyObject>::Weak = Default::default();
            __self_value = rustyswift_rt::AnyObject::ts_downgrade(&v);
            rustyswift_rt::alloc(|__this| Self { __rustyswift_self: __this, value: Field::new(__self_value) })
        }
    }

    #[test]
    fn generic_weak() {
        let p = probe();
        let b = WeakBox::init(Rc::clone(&p));
        let got: Option<Rc<Probe>> = rustyswift_rt::AnyObject::ts_upgrade(&b.value.get("WeakBox.value"));
        assert!(rustyswift_rt::ts_identical(&got, &p));
        drop((got, p));
        assert!(<Rc<Probe> as rustyswift_rt::AnyObject>::ts_upgrade(&b.value.get("WeakBox.value")).is_none());
        assert_eq!((&rustyswift_rt::Describe(&b)).ts_describe(), "main.WeakBox");
    }

    #[test]
    fn swift_type_names() {
        use rustyswift_rt::swift_type_name as n;
        assert_eq!(n::<i64>(), "Swift.Int");
        assert_eq!(n::<String>(), "Swift.String");
        assert_eq!(n::<Vec<Option<f64>>>(), "Swift.Array<Swift.Optional<Swift.Double>>");
        assert_eq!(n::<std::collections::HashMap<String, bool>>(), "Swift.Dictionary<Swift.String, Swift.Bool>");
        assert_eq!(n::<(i64, rustyswift_rt::Character)>(), "(Swift.Int, Swift.Character)");
        assert_eq!(n::<Rc<Probe>>(), "classes.Probe");
        assert_eq!(n::<()>(), "()");
    }
}
