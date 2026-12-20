# Classes (reference types): design (issue #7)

**Status:** decided and implemented. The runtime is `crates/rustyswift-rt/src/class.rs`; the lowering
is `crates/rustyswiftc/src/lower/class.rs`. The user-facing chapter is
[docs/book/reference/classes.md](../book/reference/classes.md).

**Proof:** `crates/rustyswift-rt/tests/classes.rs` contains nine Swift class programs,
hand-lowered exactly as specified here. The same programs are in `tests/run/*.swift`, where
RustySwift compiles them. Section 23 lists where the implementation differs from this document.

## 0. Decisions at a glance

| Question | Decision |
|---|---|
| Representation | The Swift type `C` is `::std::rc::Rc<C>`. The Rust struct `C` is the object's *storage*. |
| Mutable state | Each `var` stored property is a `::rustyswift_rt::Field<T>`, a cell with **per-property** dynamic exclusivity, the same rule Swift enforces on class properties. A `let` property is a plain field. |
| Method receiver | `&self` on the storage. No borrow is held across a method body. Every property access is its own short access. |
| `self` as a value | A weak self pointer in every object (`__rustyswift_self: SelfRef<C>`), filled by `Rc::new_cyclic`. |
| Initialization | Swift's two phases: properties are locals until all are set, then `::rustyswift_rt::alloc(...)`, then phase 2 with `self` = the `Rc`. |
| `deinit` | `impl Drop for C`. |
| `weak` / `unowned` | `WeakRef<C>` (`nil` once the object is dead) / `Unowned<C>` (traps once it is dead). A cycle of strong references leaks, as in Swift. |
| Identity | `===` → `::rustyswift_rt::ts_identical(&a, &b)`. `ObjectIdentifier(x)` → `::rustyswift_rt::ObjectIdentifier::new(&x)`. |
| Inheritance | Single inheritance, as in Swift (section 14). A class with subclasses, or `open`, is a trait object `Rc<dyn C__Class>`. Every other class keeps the lowering above. |
| Protocols | Conformance forwarders on `Rc<C>`. A class-constrained protocol (`: AnyObject`) is also implemented on the storage, so `any P` is `Rc<dyn P>`, which can be weak and downcast. |
| Printing | `module.Class` by default (`main.Counter`), or the class's `description`. |
| Equality | Only a user-written `==` and `hash(into:)` (no synthesis, as in Swift), in the class or global; `PartialEq`/`Hash` on the storage (section 16). `===` is identity. |
| Threads | `Rc` is `!Send`: a class object cannot cross threads, and rustc enforces it. A `Sendable` final class with only `let` properties lowers to `Arc`. |
| Moves | **Rust core:** a reference held in a local or a parameter *moves*. `copy x` is an O(1) second reference to the same object. Reading a stored property copies. |

## 1. Options evaluated

Swift class semantics that any mapping must provide: shared mutable state, mutation through a
`let` reference, identity, deterministic `deinit` when the last strong reference goes away,
weak and unowned references, a leak (not a crash) for cycles, re-entrant method calls, and a
trap on overlapping accesses to the same property.

### A. `Rc<RefCell<T>>` with one cell per object
- **For:** the textbook Rust answer. It is single-threaded like Swift's default class, refcounted, has `Weak`, and gives deterministic `Drop`.
- **Against:**
  - Exclusivity is per *object*, not per property. Swift allows `self.a` to be modified while `self.b` is read (for example, a mutating call on one property whose callee reads another). A whole-object `RefCell` panics on that valid Swift.
  - The obvious lowering of a method, `let mut s = self.borrow_mut();` for the whole body, panics on every re-entrant call (`self.helper()`, an observer calling back into its subject, recursion). Avoiding that means a borrow per statement, which still conflicts in nested expressions (`self.a = self.f()`, where `f` touches `self`).
  - The panic message ("already borrowed: BorrowMutError") cannot name the property.
- **Verdict:** rejected as specified, but its runtime model (Rc plus dynamic borrow flags) is right. Option B refines it.

### B. `Rc<C>` with a borrow flag per `var` property (chosen)
- The storage struct is immutable after allocation. Each `var` property is a `Field<T>` (a `RefCell<T>` with Swift-shaped accessors), and each `let` property is plain data.
- This **is** Swift's model. Swift enforces exclusivity dynamically, per stored property of a class, for the duration of each formal access. A read is instantaneous. A modification lasts for the `+=`, the `mutating` call or the `inout` argument. Mapping every Swift access to exactly one `Field` access gives the same traps in the same places, with the property's name in the message.
- Methods take `&self` and hold nothing, so re-entrancy is free.
- **Cost:** one word per `var` property (the borrow flag) plus one word per object (the self pointer). A Swift object has a 16-byte header, and an `Rc` allocation has 16 bytes of counts.

### C. `Arc<Mutex<T>>` / `Arc<RwLock<T>>`
- **For:** the objects are `Send + Sync`.
- **Against:**
  - Atomic refcounts and locking on every access.
  - Re-entrancy **deadlocks** (`Mutex`) instead of trapping.
  - Swift classes are not `Sendable` by default either. Swift 6 rejects sharing them across isolation domains, so this pays for something Swift does not give.
- **Verdict:** rejected as the default. Kept for the case Swift itself allows: a final, immutable `Sendable` class (section 17), which is `Arc<C>` and needs no lock.

### D. Generational arena handles (`Handle { index, generation }` into an `Arena<T>`)
- **For:** no refcounting, `Copy` handles, and cycles are free.
- **Against:**
  - Every access needs the arena. It would have to be threaded through every function or be a thread-local global.
  - Objects are never freed implicitly, so there is no `deinit` timing.
  - Stale handles are a logic error at run time, where Swift has `weak` returning `nil`.
  - Identity is a pair of integers, and objects can't be mixed with ordinary Rust APIs.
- **Verdict:** rejected. It changes the semantics (no `deinit`, manual lifetime) more than the syntax can hide.

### E. No classes: structs plus an explicit `Ref<T>` library type
- **For:** the most honest mapping. It needs no compiler work beyond a runtime type.
- **Against:**
  - Every Swift program that declares a class has to be rewritten: delegate patterns, trees with back-pointers, observers, shared counters.
  - The rewrite is mechanical, and option B performs it in the compiler.
- **Verdict:** rejected as the user-facing model. Note that B *is* E with the boilerplate generated: the handle is a plain `Rc`, so the lowered code is idiomatic Rust that any Rust crate can accept.

## 2. Representation

```swift
final class Counter {
    let name: String
    var value = 0
    weak var peer: Counter?
}
```
```rust
pub struct Counter {
    __rustyswift_self: ::rustyswift_rt::SelfRef<Counter>,                 // always first
    name: ::std::string::String,                                 // let
    value: ::rustyswift_rt::Field<i64>,                              // var
    peer: ::rustyswift_rt::Field<::rustyswift_rt::WeakRef<Counter>>,     // weak var
}
impl ::rustyswift_rt::Class for Counter {
    const NAME: &'static str = "main.Counter";                  // module.Class (section 15)
}
```

The storage struct gets **no derives** by default: no `Clone`, which is unlike structs (section 3.1).

### Stored property types

| Swift property | Rust field |
|---|---|
| `let p: T` | `p: T'` (T' is the lowered type) |
| `var p: T` | `p: ::rustyswift_rt::Field<T'>` |
| `weak var p: C?` | `p: ::rustyswift_rt::Field<::rustyswift_rt::WeakRef<C>>` |
| `weak var p: (any P)?` (P class-constrained) | `p: ::rustyswift_rt::Field<::rustyswift_rt::WeakRef<dyn P>>` |
| `weak var p: T?` (generic `T: AnyObject`) | `p: ::rustyswift_rt::Field<<T as ::rustyswift_rt::AnyObject>::Weak>` |
| `unowned let p: C` | `p: ::rustyswift_rt::Unowned<C>` |
| `unowned var p: C` | `p: ::rustyswift_rt::Field<::rustyswift_rt::Unowned<C>>` |
| `unowned(unsafe) …` | as `unowned` (checked; see deviations) |
| `var f: (A) -> B` / `var f: ((A) -> B)?` | `Field<::std::rc::Rc<dyn Fn(A') -> B'>>` / `Field<Option<::std::rc::Rc<dyn Fn(A') -> B'>>>` |
| `lazy var`, stored `class var` | rejected in v1: "`lazy` properties are not supported yet" |

Function-typed properties are `Rc<dyn Fn>`, not the usual `Box<dyn Fn>`, for two reasons. Reading the property must copy it (Swift closures are reference-counted). And the call must happen *after* the read access ends: `if let action = onTap { action() }` → `if let Some(action) = self.onTap.get("Button.onTap") { action() }`. A closure that `set`s `onTap` from inside itself must not conflict with the read. A stored closure must be `Fn`: to keep mutable state, it captures a class object.

### Types in type position

| Swift | Rust |
|---|---|
| `C` (a crate class) | `::std::rc::Rc<C>` |
| `C?`, `[C]`, `[K: C]` | `Option<Rc<C>>`, `Vec<Rc<C>>`, `HashMap<K', Rc<C>>` |
| `Self` inside a class | `::std::rc::Rc<Self>` |
| `C<T>` (a generic class) | `::std::rc::Rc<C<T'>>` |
| `any P`, where P is class-constrained | `::std::rc::Rc<dyn P>` |
| `any P`, where P is not class-constrained | `Box<dyn P>` (unchanged; a class reference inside it is boxed) |
| `AnyObject` | `::std::rc::Rc<dyn ::rustyswift_rt::ClassObject>` |
| `ObjectIdentifier` | `::rustyswift_rt::ObjectIdentifier` |
| `C` in expression or path position (`C(...)`, `C.staticMethod()`) | `C` (the storage struct carries the inits and static methods) |

The index records which crate names are classes (`Index::classes`: name → properties with
`let`/`var`/`weak`/`unowned`, their types and defaults; inits; methods; conformances).

## 3. Declarations, methods, `self`

### 3.1 The class item
For `class C: P1, P2 { … }`, a class without a superclass or subclasses (section 14 has the others):
1. `pub struct C { __rustyswift_self: ::rustyswift_rt::SelfRef<C>, <properties as in section 2> }`
   - Generic `class C<T>`: `pub struct C<T: Clone + 'static>`, with the same bounds repeated on every `impl` and on `Drop`. The `'static` is required by `Class: 'static`, and every RustySwift type is `'static`.
2. `impl ::rustyswift_rt::Class for C { const NAME: &'static str = "<module>.C"; }`, plus a `ts_description` override (section 15).
3. `impl C { inits; static methods; instance methods; computed properties }`.
4. One forwarder impl per conformance (section 12).
5. `impl ::std::ops::Drop for C` if there is a `deinit` (section 6).
6. Derives: `@derive(Debug)` is allowed, because `Field`, `SelfRef`, `WeakRef` and `Unowned` are `Debug`. `@derive(PartialEq, Eq, Hash)` is allowed and gives structural equality (section 16). `Clone`/`Copy` (and `Copyable`) are rejected: "a class is a reference type; `copy` copies the reference".

### 3.2 Instance methods and computed properties
- `func m(args) -> R { body }` → `pub fn m(&self, args) -> R { body }`, inherent on the storage.
  Call sites keep method syntax, `obj.m(args)`, which autoderefs from `Rc<C>`, `&Rc<C>` or `&C`.
- `var p: T { get }` → `pub fn p(&self) -> T'`. Setters and observers belong to issue #6. Their class form is `fn __set_p(&self, newValue: T')`, and `obj.p = v` → `obj.__set_p(v)`.
- `mutating func` in a class → error (Swift's): "'mutating' is not valid on instance methods in classes".
- `static func` / `class func` → an associated function without a receiver. In a hierarchy with metatypes (section 14), a type member is a body taking the metatype it is called on, and an overridable one a slot of the class's metatype trait ([decision note](decisions/346-class-member-overrides.md)).
- **Name clashes through `Rc`:** trait methods implemented for `Rc<T>` and in scope are found
  *before* the autoderef reaches the storage. The names are `clone`, `eq`, `ne`, `lt`, `le`, `gt`, `ge`,
  `cmp`, `partial_cmp`, `hash`, `fmt`, `as_ref`, `borrow`, `into`, `try_into`, `to_string`, `type_id`,
  `description`, `debugDescription`, and the runtime's `ts_*`. For a user method with one of these
  names, and a receiver known to be a class `C`, emit `C::m(&recv, args)`. `&Rc<C>` coerces to `&C`.

### 3.3 `self`
Inside an instance method, `self` is `&C` (the storage).

| Swift | Rust |
|---|---|
| `self.p`, `p` (a property) | see section 4 |
| `self.m(a)`, `m(a)` | `self.m(a)` |
| `self` as a value (argument, return, stored, captured by an escaping closure) | `self.__rustyswift_self.get()`, a new `Rc<C>` |
| `self === x`, `ObjectIdentifier(self)` | `ts_identical(&self.__rustyswift_self, &x)`, `self.__rustyswift_self.id()` (no retain) |
| weak store of `self` (`child.parent = self`) | `self.__rustyswift_self.weak()` |
| `[weak self]`, `[unowned self]` | `self.__rustyswift_self.weak()`, `self.__rustyswift_self.unowned()` (section 11) |

`SelfRef::get` traps inside `deinit`, because the object has no strong references left and
`self` must not escape. Swift crashes there too.

The `PartialEq` impl of a class (section 16) turns its storage references (`&C`) back into `Rc<C>`
the same way, to call the `==` body.

## 4. Property access

Notation: `N` is the string literal `"C.p"` (class name, `.`, property name, as written).
Every `Field` accessor takes `N` first, and every accessor is `#[track_caller]`.

### 4.1 Reads, writes, modifications

| Swift (`e` is a class reference, or `self`) | `let p` | `var p` |
|---|---|---|
| value read (`let x = e.p`, an argument, a return value, an operand) | `::std::clone::Clone::clone(&e.p)` | `e.p.get(N)` |
| place for a borrow (`&`, a `borrowing` argument, a receiver of a non-mutating member) | `e.p` | `e.p.read(N, \|__p\| …)` around the use, see 4.2 |
| `e.p = v` | error outside `init`: "cannot assign to property: 'p' is a 'let' constant" | `e.p.set(N, v)` |
| `e.p op= v` | error | `{ let __rhs = v; e.p.modify(N, \|__p\| *__p op= __rhs) }` |
| `e.p.mutatingMethod(a, b)` | error | `{ let __a0 = a; let __a1 = b; e.p.modify(N, \|__p\| __p.mutatingMethod(__a0, __a1)) }` |
| `f(&e.p)` (an `inout` argument) | error | `{ let __a1 = …; e.p.modify(N, \|__p\| f(__p, __a1)) }` |
| `e.p[i] = v` | error | `{ let __a0 = i; let __v = v; e.p.modify(N, \|__p\| *::rustyswift_rt::Subscript::ts_at_mut(__p, __a0) = __v) }` |
| `e.p.q = v` (`p` is a struct) | error | `{ let __v = v; e.p.modify(N, \|__p\| __p.q = __v) }` |
| `e.p.q` (`p` is a struct) | `Clone::clone(&e.p.q)` | `e.p.read(N, \|__p\| ::std::clone::Clone::clone(&__p.q))` |
| `e.p.q` (`p` is a class reference) | `e.p.q` (the place, no retain) | `e.p.get(N).q` (copy the reference, then access the other object) |

**Hoisting rule (Swift's evaluation order).** In Swift, the formal access of an `inout` or
`mutating` operand begins *after* every other argument has been evaluated. So before
`modify` begins, every operand that is not the accessed property is bound to a local, left to
right (`__a0`, `__a1`, …, `__rhs`, `__v`). This makes `self.value += self.value` and
`self.items.append(self.items.count)` legal, as in Swift.

`set` needs no hoisting: Rust evaluates the argument before `set` takes its borrow.

**Old values die after the access.** `set` and `replace` drop the old value *after* releasing
the borrow. A `deinit` triggered by overwriting a property may therefore read that property.

Top-level variables that functions use reuse this table unchanged (#220): each is a field of a
thread-local struct, and `counter` is lowered as the property `__tsG.counter`. See "Global
variables" in [DESIGN.md](../DESIGN.md#statics-and-top-level-constants).

### 4.2 Projections without copies (an optimization)
`get` clones the value. That is O(1) for numbers, `Character`, class references and closures,
but O(n) for `String`, arrays and dictionaries, where Swift's copy-on-write is O(1). When the
whole operation applied to a `var` property is **runtime or std code that runs no user code**,
the lowering may read in place:

```text
e.items.count                 →  e.items.read("C.items", |__p| __p.ts_count())
e.name.isEmpty                →  e.name.read("C.name", |__p| __p.isEmpty())
e.items[i]                    →  { let __a0 = i; e.items.read("C.items", |__p| ::rustyswift_rt::SubscriptGet::ts_get(__p, __a0)) }
e.items.contains(x)           →  { let __a0 = x; e.items.read("C.items", |__p| __p.ts_contains(__a0)) }
borrowing argument f(e.items) →  e.items.read("C.items", |__p| f(__p))         (f is a crate function: a read access for the call, as in Swift)
```

The rule is: no closure arguments, no calls to crate functions or methods, except a direct
`borrowing` call as in the last row. Anything else uses `get` first. For example,
`e.items.map { … }` → `e.items.get(N).ts_map(…)`, because the closure might mutate `e.items`.
Swift does not trap there (it copied the array), so neither may we.

### 4.3 Weak and unowned properties

| Swift | Rust |
|---|---|
| read `e.w` (`weak var w: C?`) | `e.w.load(N)` → `Option<Rc<C>>` |
| `e.w = x` (`x: C` or `C?`, any expression) | `e.w.set(N, ::rustyswift_rt::WeakRef::from_optional(::rustyswift_rt::ts_strong(&x)))` |
| `e.w = x` into `(any P)?` | `e.w.set(N, ::rustyswift_rt::WeakRef::from_optional(::rustyswift_rt::ts_strong(&x).map(\|__o\| -> ::std::rc::Rc<dyn P> { __o })))` |
| `e.w = self` | `e.w.set(N, self.__rustyswift_self.weak())` |
| `e.w = nil` | `e.w.set(N, ::rustyswift_rt::WeakRef::nil())` |
| read `e.u` (`unowned let u: C`) | `e.u.get()` → `Rc<C>`, which traps if the object is gone |
| init store `self.u = x` | `__self_u = ::rustyswift_rt::Unowned::from(x)` (or `from(&x)` for a place) |
| generic `weak var w: T?`: read / store | `<T as ::rustyswift_rt::AnyObject>::ts_upgrade(&e.w.get(N))` / `e.w.set(N, ::rustyswift_rt::AnyObject::ts_downgrade(&x))` |
| a local `weak var w = x` | `let mut w = ::rustyswift_rt::WeakRef::from_optional(::rustyswift_rt::ts_strong(&x));`, and each read is `w.get()` |

`ts_strong(&x)` takes a *reference*, so a weak store never moves the source. `thermostat.observer = screen`
leaves `screen` usable, as in Swift. The `.map(|__o| -> Rc<dyn P> { __o })` performs the unsizing
coercion that cannot happen inside `Option`. It is the identity when `x` is already `any P`.

## 5. Initialization

Swift's rules: every stored property must be set before `self` is used (phase 1). After that,
`self` may be used freely (phase 2). The lowering mirrors this with locals.

### 5.1 Designated `init`
```swift
init(name: String) {
    self.name = name                       // phase 1
    self.button = Button(title: "OK")      // phase 1; `taps` has a default
    button.onTap = { [weak self] in … }    // uses self: phase 2 starts here
}
```
```rust
pub fn init__name(name: ::std::string::String) -> ::std::rc::Rc<Self> {
    let __self_name: ::std::string::String;            // `let` property: immutable local
    let __self_button: ::std::rc::Rc<Button>;
    let mut __self_taps: i64 = 0i64;                    // `var` property: mutable, default applied
    __self_name = name;
    __self_button = Button::init__title(::std::string::String::from("OK"));
    let __self_obj = ::rustyswift_rt::alloc(|__this| Self {
        __rustyswift_self: __this,
        name: __self_name,
        button: __self_button,
        taps: ::rustyswift_rt::Field::new(__self_taps),
    });
    __self_obj.button.onTap.set("Button.onTap", Some(::std::rc::Rc::new({ /* section 11 */ })));
    __self_obj
}
```
Algorithm:
1. **Locals.** For each stored property `p`, in declaration order, declare `__self_p` with its lowered type:
   - `let` properties use an immutable local, so assigning twice is rustc's E0384, reported as Swift's "immutable value 'self.p' may only be initialized once";
   - `var` properties use `let mut`;
   - the default value is applied as the initializer;
   - `var p: T?` without a default starts as `None`, `weak var` as `WeakRef::nil()`.
2. **Phase 1.** Walk the body's top-level statements. A statement is *phase-1-safe* if every use of `self` in it (explicit, or an implicit member) is:
   - an assignment to a stored property, or
   - a read of a stored property,

   and it contains no closure that mentions `self`. In phase 1, `self.p` is the local `__self_p` (written `__self_p = v`, read `Clone::clone(&__self_p)`). The stored-property *wrapping* has not happened yet, so weak and unowned stores in phase 1 are `__self_p = WeakRef::from_optional(ts_strong(&v))` or `Unowned::from(v)`. Nested `if`/`switch` statements are phase-1-safe when their contents are. rustc's definite-initialization check then verifies every path.
3. **Allocation.** Before the first statement that is not phase-1-safe, or at the end of the body, emit:
   ```rust
   let __self_obj = ::rustyswift_rt::alloc(|__this| Self { __rustyswift_self: __this, p: <wrap>(__self_p), … });
   ```
   Here `<wrap>` is `::rustyswift_rt::Field::new` for `var` properties and nothing for `let` properties.
4. **Phase 2.** `self` is `__self_obj`, an `Rc<Self>`:
   - `self.p` follows section 4 with `e = __self_obj`;
   - `self` as a value is `Clone::clone(&__self_obj)`;
   - `[weak self]` is `__self_obj.__rustyswift_self.weak()`.
5. **Result.** The body's tail is `__self_obj`. When nothing is left after the allocation, the tail is the `alloc(...)` expression itself. A bare `return` in phase 2 is `return __self_obj`.
6. **Diagnostics.** Using a local before it is assigned (E0381) is reported as Swift's "'self' used before all stored properties are initialized" when the use is the `alloc`, or "return from initializer without initializing all stored properties" when it is a `return`.

`init?` returns `Option<Rc<Self>>`: `return nil` → `return None`, and the tail is `Some(__self_obj)`.
A failure in phase 2 drops the object, so its `deinit` runs (as in Swift).
`init() throws(E)` returns `Result<Rc<Self>, E>`, following the `throws` rules in DESIGN.md.

### 5.2 Default initializer
A class with no `init` whose properties all have defaults (optional `var`s default to `nil`) gets
`pub fn init() -> Rc<Self>`, which is steps 1, 3 and 5 with an empty body. `C()` → `C::init()`.
Classes have **no memberwise initializer** (Swift has none), so `C(x: 1)` without an `init(x:)`
is an error. A class with a property that has no default and no `init` gets an error: "class 'C' has no initializers".

### 5.3 Convenience initializers
```swift
convenience init() { self.init(name: "anon"); log("made") }
```
```rust
pub fn init() -> ::std::rc::Rc<Self> {
    let __self_obj = Self::init__name(::std::string::String::from("anon"));
    log(…);
    __self_obj
}
```
- Statements before `self.init(…)` must not use `self`.
- Failable delegation: `let Some(__self_obj) = Self::init__x(…) else { return None };`
- Throwing delegation: `let __self_obj = Self::init__x(…)?;`
- `self.init` in an init not marked `convenience` gives Swift's error: "designated initializer for 'C' cannot delegate (with 'self.init'); did you mean this to be a convenience initializer?"
- `required init` follows Swift's rules (section 14).

### 5.4 Construction
`C(args)` → `C::init__labels(args)`, using the mangled labels as for struct inits.
`C<Int>(args)` → `C::<i64>::init__labels(args)`.

## 6. `deinit`
```swift
deinit { print("\(name) removed") }
```
```rust
impl ::std::ops::Drop for Screen {
    fn drop(&mut self) {
        /* body, with `self` the storage: property access as in section 4 */
    }
}
```
- The body runs when the last strong reference is dropped, then the properties are destroyed in declaration order. Releasing a property may run other `deinit`s, so a tree cascades (see the `tree` test).
- Methods may be called: they take `&self`.
- `self` as a value traps ("`self` escaped from `deinit`"), and so does `weak`/`unowned` capture of `self`.
- `deinit` in a generic class: `impl<T: Clone + 'static> Drop for C<T>`.
- Dropping a long chain of objects (a 100k-node linked list) recurses and can overflow the stack. Swift has the same problem.

## 7. Mutation through `let`

`let c = Counter(); c.value = 5` lowers to `let c = Counter::init(); c.value.set("Counter.value", 5i64);`.
All mutation goes through `&self` on `Field`s, so an immutable binding of the reference is
enough. `var c = Counter()` → `let mut c`, which is needed only to *rebind* the reference (`c = other`).
`let` properties of a class stay immutable after `init`, as in Swift (section 4.1, first column).

## 8. Moves and copies of references (Rust core)

A class reference is a value of type `Rc<C>`, and **values move**:

| Swift | Rust | Note |
|---|---|---|
| `let b = a` | `let b = a;` | moves; later uses of `a` are a borrow error, and the diagnostic suggests `copy a` |
| `let b = copy a` | `let b = ::std::clone::Clone::clone(&a);` | O(1): a second reference to the *same* object |
| `f(a)` (owned parameter) | `f(a)` | moves the reference into `f` |
| `f(a)` (`borrowing C` parameter) | `f(&a)` | **the recommended convention for class parameters** |
| `let x = obj.p` (a property) | `obj.p.get(N)` / `Clone::clone(&obj.p)` | reading a property always copies, because nothing can move out of a shared object |
| `opt!.m()` where `opt: C?` is a local | `(*opt.as_ref().unwrap()).m()` | forcing an optional in receiver or place position borrows; in value position it moves, as for other types |

## 9. Identity

| Swift | Rust |
|---|---|
| `a === b` | `::rustyswift_rt::ts_identical(&a, &b)` |
| `a !== b` | `!::rustyswift_rt::ts_identical(&a, &b)` |
| `ObjectIdentifier(a)` | `::rustyswift_rt::ObjectIdentifier::new(&a)` |

The operands may be `Rc<C>`, `Option<Rc<C>>`, `Rc<dyn P>`, `SelfRef`, `WeakRef`, `Unowned`, or a
reference to any of these (`ObjectRef`). Two `nil`s are identical, as in Swift. A weak property is
read first: `ts_identical(&e.w.load(N), &x)`.

`ObjectIdentifier` is `Copy + Eq + Ord + Hash` and prints as `ObjectIdentifier(0x0000…)`. It does
not retain the object. An operand that is not a class reference fails with "the trait `ObjectRef`
is not implemented". The diagnostic rewriter maps that to Swift's "argument type 'T' expected to
be an instance of a class or class-constrained type".

## 10. Weak, unowned, and cycles

- `WeakRef<T>` (`Option<rc::Weak<T>>`) reads as `Option<Rc<T>>`, and as `nil` once the object is deallocated.
- `Unowned<T>` reads as `Rc<T>`, or traps: "Fatal error: Attempted to read an unowned reference but object 0x… was already deallocated" (Swift's message).
- **A cycle of strong references leaks, as in Swift.** Two objects that point at each other
  through `var p: C?` are never freed, and their `deinit`s never run (`lifetimes` test).
  Neither Swift nor RustySwift collects cycles. The fix is the same in both: `weak` or `unowned`.

## 11. Closures that capture class references and `self`

| Swift | Rust |
|---|---|
| non-escaping closure using `self.p` / `obj` | an ordinary closure: it borrows `self: &C` / `obj: &Rc<C>`, and property access is per section 4 |
| escaping closure (returned, stored in a property, passed to an escaping parameter) using `self` strongly | `{ let __self = self.__rustyswift_self.get(); move \|…\| { …__self… } }` (strong: a cycle if stored in `self`, as in Swift) |
| `{ [weak self] in … }` | `{ let __weak_self = self.__rustyswift_self.weak(); move \|…\| { … } }`. Inside, `self` is `C?`: `guard let self else { return }` → `let Some(__self) = __weak_self.get() else { return };`, then `self` → `__self`. `self?.m()` → optional chaining on `__weak_self.get()` |
| `{ [unowned self] in … }` | `{ let __unowned_self = self.__rustyswift_self.unowned(); move \|…\| { … } }`. Each use of `self` is `__unowned_self.get()`, which traps if the object is gone |
| `{ [obj] in … }` (a class reference) | `{ let obj = ::std::clone::Clone::clone(&obj); move \|…\| … }`: captures a second reference, and the outer `obj` stays usable |
| `{ [weak obj] in … }` | `{ let __weak_obj = ::rustyswift_rt::WeakRef::from_optional(::rustyswift_rt::ts_strong(&obj)); move … }`. Each use of `obj` (type `C?`) is `__weak_obj.get()` |
| `{ [unowned obj] in … }` | `{ let __unowned_obj = ::rustyswift_rt::Unowned::from(&obj); move … }`. Each use is `__unowned_obj.get()` |

- In `init` phase 2, the `self` above is `__self_obj`, and `__self_obj.__rustyswift_self` works through `Rc`'s deref.
- **Returned closures from methods** are `impl FnMut(..) -> R + use<>`, or `use<T, …>` listing the generic type parameters in scope. Without it, edition 2024's return-position `impl Trait` captures the `&self` lifetime, and the caller cannot drop the object while holding the closure. That was found while writing the `weak_self` test.
- A closure literal stored into a function-typed property is wrapped: `Some(::std::rc::Rc::new(closure))`. The coercion to `Rc<dyn Fn()>` happens at the `Some` argument.

Parser work (currently it rejects these): `weak`, `unowned`, `unowned(safe)` and `unowned(unsafe)` in capture lists, `[x = expr]` capture initializers, `weak`/`unowned` declaration modifiers, `deinit`, `convenience`, `final`, `===`, `!==`, and `guard let self`.

### 11.1 Optional chaining (needed for classes, issue #6)
| Swift | Rust |
|---|---|
| `a?.m(x)` | `match &(a) { Some(__o) => Some(__o.m(x)), None => None }` |
| `a?.p` | `match &(a) { Some(__o) => Some(<read of __o.p>), None => None }` |
| `a?.p?.q` | `match &(a) { Some(__o1) => match &(<read of __o1.p>) { Some(__o2) => Some(<read of __o2.q>), None => None }, None => None }` |
| `a?.p = v` | `if let Some(__o) = &(a) { <write __o.p = v> }`: `v` is evaluated only when `a` is non-nil, as in Swift |
| statement `observer?.didChange(to: v)` | the `match` as a statement; the `Option<()>` is discarded |

Matching on `&(a)` borrows, so a local `a` is not moved. A temporary (`self.observer.load(N)`)
lives until the end of the `match`. `__o` is `&Rc<C>`, and members autoderef.

## 12. Protocols

### 12.1 Conformance of a class to any protocol
Every instance method is inherent on the storage (section 3). A conformance emits **forwarders**,
so the bodies are lowered once:
```rust
impl P for ::std::rc::Rc<C> {                // makes `T: P` generics and `Box<dyn P>` accept a `C`
    type Item = i64;                         // associated types, if any
    fn m(&self, a: A) -> R { C::m(self, a) } // `&Rc<C>` coerces to `&C`
    fn mm(&mut self) { C::mm(self) }         // a `mutating` requirement; classes satisfy it non-mutating
    fn make() -> Self { C::make() }          // a static requirement returning `Self` (= `Rc<C>`)
}
```
- Requirements satisfied by a protocol-extension default are not forwarded.
- `C::m` names the inherent function, which takes precedence over the trait method of the same name, so there is no recursion.
- Swift's rule that a class property can satisfy a `{ get set }` requirement is issue #6's setter rule.

### 12.2 Class-constrained protocols (`protocol P: AnyObject`, `protocol P: class`)
```rust
pub trait P: ::rustyswift_rt::ClassObject {
    fn m(&self, a: A);                       // only `&self` methods (Swift forbids `mutating` here)
}
// generated once per class-constrained protocol: class references conform too
impl<__T: ?Sized + P> P for ::std::rc::Rc<__T> {
    fn m(&self, a: A) { (**self).m(a) }
}
// per conformance `class C: P`: on the storage, so `Rc<C>` unsizes to `Rc<dyn P>`
impl P for C {
    fn m(&self, a: A) { C::m(self, a) }
}
```
- **`any P` is `Rc<dyn P>`**, so it can be stored weakly (`WeakRef<dyn P>`), compared with `===`, printed (through the `ClassObject` supertrait: the dynamic class's description) and downcast (section 13).
- A value flowing into an `any P` slot is cast with `(e) as ::std::rc::Rc<dyn P>`. That is an unsizing coercion, or a no-op when `e` is already `any P`. Function arguments and annotated `let`s coerce without the cast, but array literal elements (`[Circle(…), copy square]`) do not, so the lowering always casts.
- Static requirements returning `Self`, and associated types, are rejected on class-constrained protocols in v1. They have no meaning for `dyn P`.
- `ClassObject` is implemented for every `Class` and for `Rc<T: ClassObject>`, so the blanket impl satisfies the supertrait.

### 12.3 `AnyObject`
- As a constraint, `T: AnyObject` → `T: ::rustyswift_rt::AnyObject`. This implies `Clone + 'static + ObjectRef`, and gives `ts_id()`, `ts_downgrade`/`ts_upgrade` and the associated `Weak` type. It is implemented for `Rc<T>` and for `Arc<T>`.
- As a type, `AnyObject` → `Rc<dyn ::rustyswift_rt::ClassObject>`.
- In a `where` clause or a protocol inheritance list, it marks the protocol class-constrained (12.2).

## 13. Casts

| Swift | Rust (`x: Rc<dyn P>` or `Rc<dyn ClassObject>`) |
|---|---|
| `x as? C` | `::rustyswift_rt::ts_downcast::<C, _>(&x)`, giving `Option<Rc<C>>` |
| `x is C` | `::rustyswift_rt::ts_downcast::<C, _>(&x).is_some()` |
| `x as! C` | `::rustyswift_rt::ts_downcast::<C, _>(&x).unwrap()` |
| `c as AnyObject`, `c as any P` | `(c) as ::std::rc::Rc<dyn ::rustyswift_rt::ClassObject>`, `(c) as ::std::rc::Rc<dyn P>` |

Casts from a `Box<dyn P>` existential (a protocol that is not class-constrained) are outside this issue.

## 14. Inheritance

Single inheritance is implemented as in [proposals/class-inheritance.md](proposals/class-inheritance.md).
The proposal is the design. The decision notes of its steps record where the implementation
differs from it:
- [step 1](decisions/346-inheritance-step1.md): the hierarchy and Swift's declaration checks;
- [step 2](decisions/346-inheritance-step2.md): layout, dispatch, `super`, upcasts and
  designated initializers;
- [step 3](decisions/346-inheritance-step3.md): the initializer rules;
- [step 4](decisions/346-inheritance-step4.md): properties, subscripts and statics;
- [step 5](decisions/346-inheritance-step5.md): casts, protocols, `T: Base`, `deinit` chains
  and printing;
- [step 6](decisions/346-inheritance-step6.md): libraries and `open`;
- [step 7](decisions/346-inheritance-step7.md): generic classes;
- [generic hierarchies](decisions/346-inheritance-generic-leftovers.md): `where` clauses,
  `Equatable` and `Hashable`, and another module's generic classes;
- [`Equatable` and `Hashable`](decisions/346-class-equatable-hashable.md), and
  [a library's `==` on a client's subclasses](decisions/346-library-class-eq.md);
- [`Comparable`](decisions/346-class-comparable.md);
- [protocols adopted through inherited members](decisions/378-adopt-inherited-member.md);
- [covariant overrides](decisions/350-covariant-overrides.md);
- [overridden `class func` / `class var`, metatypes and `required init` through them](decisions/346-class-member-overrides.md), and [the leftovers of #553](decisions/553-class-type-member-leftovers.md);
- [generic and `async` methods](decisions/346-generic-async-methods.md);
- [a client's override of an `open` generic method](decisions/423-open-generic-methods.md);
- [`Self` results on subclasses](decisions/self-results.md);
- [the lowering-identity check](decisions/346-inheritance-lowering-check.md).

This section summarizes the result.

**Kinds of classes** (`inherit::Hierarchy`). A class is one of three kinds:
- *plain*: no superclass, no subclass, not `open`. Lowered as sections 2 to 13 describe, byte for
  byte as before inheritance existed. `tests/lowering/same_as_base.sh` checks this in CI.
- *dispatch*: it has a subclass in the crate, or it is `open`. Its Swift type is
  `Rc<dyn C__Class>`, a trait object.
- *leaf*: it has a superclass and no subclass. Its type is `Rc<C>`, and its calls are static.

**Layout.** A dispatch class `C` has:
- `C__Fields`, its own stored properties;
- `trait C__Class: Parent__Class`, or `: ClassObject + Debug` for a root. The trait has the
  accessors `__f_C()` and `__self_C()`, a default method `__C__m` per member body, and a slot `m`
  per overridable member, whose default calls the nearest body.

A concrete class's storage embeds one field struct per level (`struct Dog { __rustyswift_self,
__f_Animal: Animal__Fields, __f_Dog: Dog__Fields }`). It implements each ancestor's trait, and
overrides a slot to call its own body. A property of an ancestor is
`x.__f_Animal().name`.

**Members.**
- `super.m()` calls the ancestor's body (`self.__Animal__m()`).
- A designated `init` of a dispatch class is a part function, `__part_init…(…, alloc_)`. Each
  level adds its fields and calls its superclass's part function, and the most derived class
  allocates. Swift's two-phase rules, implicit `super.init()`, inherited designated and
  convenience inits, `required` and `override init` follow Swift.
- Overridden computed properties, stored properties overridden with observers or accessors
  (made virtual), subscripts and `final` members are supported. Statics are reached through the
  chain.
- **Type members.** A hierarchy with an overridable type member (`class func`, computed
  `class var`, `required init`) or an `open` root has metatypes: `trait C__Meta` per class, a
  unit `C__Type` per class implementing its chain's traits, and `C.Type` as
  `ClassType<dyn C__Meta>`. A type member's body takes the metatype it was called on, so
  `Self.m()` in an inherited member reaches the subclass's override; `type(of: obj)`,
  `Self` in an instance method, `t.init()` and `super.m()` work as in Swift
  ([decision note](decisions/346-class-member-overrides.md)). Type members of extensions take
  the metatype too, and `async` type members and failable, throwing and `async` `required`
  initializers have slots ([#553](decisions/553-class-type-member-leftovers.md)).

**Values.**
- An upcast is Rust's unsizing coercion, `(v) as Rc<dyn Animal__Class>`, at every coercion
  site: annotations, arguments, array literals (with Swift's class join), returns and optionals.
- A downcast (`as?`, `as!`, `is`) asks the object's class: `Class::ts_cast` with the target's
  `TypeId`.
- `T: Animal` is `T: Animal__Class`, which `Rc` of any class in the hierarchy implements.
- Protocol conformances are inherited. A requirement met by an overridable member dispatches.
- `deinit` runs the class's body, then each superclass's.
- `print` shows the dynamic class (`main.Dog`), or the nearest `description`.
- `==` and `hash(into:)` declared on a base apply to its subclasses.

**Generic classes** are dispatch traits with parameters (`Box__Class<T>`). A subclass spells its
ancestors' parts with the arguments it gives them (`impl Box__Class<i64> for IntBox`).
A `where T: P` clause is a bound on the parameter.

**Libraries.** An `open class` exports its trait, its field struct and its part functions.
`#[doc(hidden)]` hides the part functions. A client's subclass lowers like a subclass in the
library. Swift's access rules hold: only `open` classes and members can be subclassed or
overridden from another module.

**What stays different from Swift** is listed in section 11 of the proposal. Errors that say
"not supported in RustySwift yet" mark the shapes not implemented. `docs/book/reference/classes.md`
lists them for users.

**The protocol style.** Before inheritance, the recommended replacement was a protocol
hierarchy: a class-constrained protocol with an extension for shared behavior, `final` classes
conforming to it, and composition for shared state (the `shapes` test, lowered in full in
`crates/rustyswift-rt/tests/classes.rs`). It still works and is still what the book recommends first,
as Swift's own guidance does. A class that has no subclass and is not `open` costs nothing
extra: it is a plain class.

## 15. `final`, printing, module name

- **`final`** on a class or a member forbids subclassing or overriding it, as in Swift. A `final` member is an inherent method, not a slot of the dispatch trait (section 14).
- **Printing.** `print(obj)`, `"\(obj)"` and `String(describing: obj)` go through `Describe` →
  `SwiftDescription for Rc<T: ClassObject>` → `Class::ts_description`. The default is `Class::NAME`:
  `"<module>.<Class>"`, which is what Swift prints for a class without a `description`.
  `Optional(main.C)`, `[main.C, main.C]` and `nil` follow from the existing impls.
  - **Module name**: the crate name if it is a valid Swift identifier (it does not start with a
    digit), else `main`. swiftc names the module after the file in the same way, so
    `tests/run/bank_account.swift` prints `bank_account.Account`.
  - **`CustomStringConvertible`**: override `fn ts_description(&self) -> String { self.description() }`,
    and also emit `impl ::std::fmt::Display for C` (writing `self.description()`), so that
    `Rc<C>: Display` satisfies `T: CustomStringConvertible` bounds.
  - **Generic classes** print their arguments as Swift does (`main.Stack<Swift.String>`): override with
    `String::from(Self::NAME) + "<" + &::rustyswift_rt::swift_type_name::<T>() + ">"`, with arguments
    separated by `", "`. `swift_type_name` maps `i64`, `String`, `Vec<_>`, `Option<_>`, `HashMap<_, _>`,
    `Character`, tuples, crate types and `Rc<C>` to Swift spellings.
- **Exclusivity trap message**, modeled on Swift's (which names an address where we name the property):
  `Simultaneous accesses to Counter.value, but modification requires exclusive access. Previous access (a modification), current access (a read). Fatal access conflict detected.`
  The panic location is the `.swift` access, through `#[track_caller]`.

## 16. Equality and hashing

Swift synthesizes no `Equatable`/`Hashable` for classes, and neither does rustyswift. A class
conforming to `Equatable` without a `==`, or to `Hashable` without `hash(into:)`, gets Swift's
"type 'C' does not conform to protocol 'Equatable'" with a note saying what to declare.

- **`==`** is `static func == (lhs: C, rhs: C) -> Bool` in the class or an extension, or a
  global `func == (lhs: C, rhs: C) -> Bool`. Either way the body becomes a function taking the
  two references (`C::ts_op_eq(lhs: Rc<C>, rhs: Rc<C>)`, or a free `ts_op_eq`; a `borrowing`
  operand is `&Rc<C>`). `PartialEq` goes on the storage, which `Rc<C>: PartialEq` delegates to:
  ```rust
  impl ::std::cmp::PartialEq for C {
      fn eq(&self, __rhs: &Self) -> bool { C::ts_op_eq(self.__rustyswift_self.get(), __rhs.__rustyswift_self.get()) }
  }
  ```
  So `a == b` (`Cmp(&a, &b).ts_eq()`), `contains`, `firstIndex(of:)` and `T: Equatable` work on
  references. The impls are emitted after the whole crate is lowered (`class_eq_impls`), because
  a global `==` can come after the class.
- **`Hashable`**: `func hash(into hasher: inout Hasher)` gives `impl Hash for C` (calling it
  through `ts_hash_with`) plus `impl Eq for C`, so a class is a `Set` element and a `Dictionary`
  key. The usual identity form, `hasher.combine(ObjectIdentifier(self))`, works too.
- **In a hierarchy** (proposal section 5), each class gets the `==` of the nearest class of its
  chain that has one. The impls go on each concrete storage and on `dyn C__Class`, and the
  operands are upcast references of the declaring class (`Animal__Class::__self_Animal(self)`).
  So a base's `==` compares subclass values, and `Rc<dyn Dog__Class>` and `Rc<Puppy>` compare and
  hash like `Animal`s. `hash(into:)` is an ordinary method, so an override is dispatched. With
  operands of two different classes (`dog == animal`), both are lent as references of the
  nearest common superclass, as Swift's overload resolution does.
- **`<`** (`Comparable`) works the same way: `static func <` or a global `func <` on two values
  of the class becomes `C::ts_op_lt` (or `ts_op_lt`), and the class gets `PartialOrd` from the
  nearest `<` of its chain. `partial_cmp` is `Less` if `a < b`, `Greater` if `b < a`, else
  `Equal`, as for a struct. So `<`, `>`, `<=`, `>=`, `sort()`, `min()` and `max()` work, and
  mixed operands are lent as the nearest common superclass. A `Comparable` class without a `<`
  is Swift's error; a `<` of a class that is not `Comparable` is an ordinary operator (below).
- **Other operators** (`+`, `*`, prefix `-`, `+=`, and a `<` outside `Comparable`): Rust's `Add`
  cannot be implemented for `Rc<C>` (the orphan rule). Each operator is a method of a
  crate-local trait, `__TsOp_add<R>` (`add(self, R) -> Output`), `__TsOp_add_assign<R>`,
  `__TsOp_neg` or `__TsOp_lt<R>`, implemented on the operand types (`Rc<C>`, `f64`, …) by every
  operator function with a class operand. A use with a class operand is a call,
  `crate::__TsOp_add::add(a, b)`, so the overload is picked by the operand types; an operand of
  a subclass is lent as the class that declares the operator (`dog.__self_Animal()`), and a named
  operand is copied, as for a struct's operator. `sorted(by: <)` over class values is
  `{ $0 < $1 }`. A compound operator on a class value stored in a class's property
  (`w.m += x`) gets the property, applies the operator to the copy and sets it back, as a
  property with a setter does (#366). A library's operators on its classes are its traits'
  (the root's `pub trait __TsOp_add`): a client's use calls `::Lib::__TsOp_add::add(a, b)` when
  the library's interface declares the operator (`extern_op_crate`), and a client's own
  operator on a library class is the client's trait.
- **Across modules:** a library's public `==` (`<`) is public. A global one is named
  `ts_op_eq_C` (`ts_op_lt_C`), so a client finds it from the library's interface. A client's subclass of a
  library class gets `PartialEq` (and `Hash`) from the library's `==` and `hash(into:)`
  (`extern_class_eqs`).
- **Not supported:** a `==`, or the `<` of a `Comparable` class, between a class and another
  type, and a generic global `==` or `<` on a class. Each is an error saying so.
- `@derive(PartialEq, Hash)` on a class is allowed and gives **structural** equality over the
  properties (`SelfRef` compares equal and hashes to nothing). That is not Swift.
- `===` is always available and never conflicts with `==`.

## 17. Sendable and threads

- Class objects are `Rc`, which is `!Send + !Sync`. Moving one into `std::thread::spawn`, or into any `Send` bound, is a compile error.
  The rewriter should say: "`C` cannot be sent between threads safely: class instances are not `Sendable`".
  This matches Swift 6's strict-concurrency checking of non-Sendable classes.
- A `final class C: Sendable` whose stored properties are all `let`s of `Sendable` types (Swift's own rule) lowers to (implemented: `lower/sendable.rs`, stage 1 of [multithreaded-concurrency.md](proposals/multithreaded-concurrency.md)):
  - `Arc<C>` in type position (`Lcx::class_ref_path`), so `C: Send + Sync` follows from its fields through Rust's auto traits;
  - `::rustyswift_rt::alloc_sendable(|__this| C { __rustyswift_self: __this, … })` at the end of `init`'s phase 1 (`Arc::new_cyclic`);
  - a `SendableSelfRef<C>` (a `sync::Weak`) as the self pointer, so `self` can be used as a value; no `Field`s.

  The conformance can be declared on the class, in an extension, or through a protocol that refines `Sendable`. A class that conforms but breaks the rule keeps `Rc` and gets Swift 6's error: "non-final class 'C' cannot conform to the 'Sendable' protocol", "class 'C' cannot conform to the 'Sendable' protocol" (a superclass that is not Sendable), "stored property 'x' of 'Sendable'-conforming class 'C' is mutable", or "… has non-Sendable type 'K'" / "… contains non-Sendable type 'K'" (`[K]`, `K?`). Sendability is Swift's: value types are inferred from what they store, function types must be `@Sendable`, generic parameters must be constrained to `Sendable`, and `any P` needs `P: Sendable`.

  Identity, printing, `Equatable`/`Hashable`, protocol conformances (`impl P for Arc<__T>` forwarders) and `as?` from an `any P` (`__ts_send_object`) work for `Arc`. `weak`/`unowned` references to such a class (and `[weak self]` in it, or an `unowned let` it stores) are `WeakRef<C, Arc<C>>` / `Unowned<C, Arc<C>>` (`RefPtr` names the strong reference; `Rc` by default). A class-constrained protocol that refines `Sendable` has only such classes, so its existential is `Arc<dyn P>` (casts back with `ts_downcast_arc`). Where an `Rc` of a class object is expected (`AnyObject`, an `Rc<dyn P>` existential, a thrown `ClassError`), the object is wrapped: `ts_share(obj)`, an `Rc<SharedObject<C>>` whose identity (`ClassObject::ts_addr`), description, casts (`ts_downcast_shared`) and weak references (`RcWeak::Shared`, which makes a new wrapper when read) are the `Arc` object's.
- A `@Sendable` function type is `Arc<dyn Fn + SwiftSendable>` when stored (stage 2), so a Sendable class can store one; an `async` one cannot be stored in it yet (stage 3).
- `@unchecked Sendable` is stage 6 of the proposal. Actors keep their class lowering (`Rc`) until stage 4. `T: Sendable` is `T: SwiftSendable` (`rustyswift_rt::sendable`), an auto trait that no class storage has (each holds a `SelfRef`, which is `!SwiftSendable`) except a Sendable class's and an actor's (`impl SwiftSendable for A`).

## 18. Generics

- A generic class: `struct C<T: Clone + 'static>` (section 3.1). Class references are `Clone` (an `Rc` bump), so a class can be the element of any generic container or algorithm: `[Node]` is `Vec<Rc<Node>>`, and `ts_map` hands out cheap clones.
- `T: AnyObject`: see 12.3. A generic `weak var x: T?` uses the associated `Weak` type (section 4.3).
- A generic `<T: P>` with a class argument requires `Rc<C>: P`. Section 12's forwarders provide it.

## 19. Interaction with Unicode `Character` and strings

- `Character` properties are `Field<::rustyswift_rt::Character>`. `Character` is `Copy`, so `get` is a 24-byte copy.
- `String` properties read in place for runtime operations (section 4.2), so `obj.name.count` counts grapheme clusters without cloning: `obj.name.read(N, |__p| __p.ts_count())`. Comparisons of string properties go through `Cmp`, so they use canonical equivalence (DESIGN.md "Unicode strings").
- Class and property names may be any Swift identifier that is also a Rust identifier, which covers Unicode letters (`class Café`). Rust normalizes identifiers to NFC. The `NAME` string and exclusivity messages use the spelling as written. Emoji identifiers are not Rust identifiers and are rejected, as they are elsewhere.
- `===` on `String`, `Character` or any other value type is a compile error (section 9). `[ObjectIdentifier: V]` and `Set<ObjectIdentifier>` work as Swift's.
- `swift_type_name::<Character>()` is `Swift.Character`.

## 20. Worked example

```swift
final class Counter: CustomStringConvertible {
    let name: String
    var value = 0
    init(name: String) { self.name = name }
    func increment(by step: Int = 1) { value += step }
    var description: String { "\(name)=\(value)" }
    deinit { print("bye \(name)") }
}
let c = Counter(name: "hits")
let d = copy c
d.increment(by: 2)
print(c, c === d)          // hits=2 true
```
```rust
pub struct Counter {
    __rustyswift_self: ::rustyswift_rt::SelfRef<Counter>,
    name: ::std::string::String,
    value: ::rustyswift_rt::Field<i64>,
}
impl ::rustyswift_rt::Class for Counter {
    const NAME: &'static str = "main.Counter";
    fn ts_description(&self) -> ::std::string::String { self.description() }
}
impl ::std::fmt::Display for Counter {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result { f.write_str(&Self::description(self)) }
}
impl Counter {
    pub fn init__name(name: ::std::string::String) -> ::std::rc::Rc<Self> {
        let __self_name: ::std::string::String;
        let mut __self_value: i64 = 0i64;
        __self_name = name;
        ::rustyswift_rt::alloc(|__this| Self { __rustyswift_self: __this, name: __self_name, value: ::rustyswift_rt::Field::new(__self_value) })
    }
    pub fn increment__by(&self, step: i64) {
        { let __rhs = step; self.value.modify("Counter.value", |__p| *__p += __rhs) };
    }
    pub fn description(&self) -> ::std::string::String {
        /* interpolation of (Clone::clone(&self.name)) "=" (self.value.get("Counter.value")) */
    }
}
impl ::std::ops::Drop for Counter {
    fn drop(&mut self) { /* print("bye \(name)") with Clone::clone(&self.name) */ }
}
// top level
let c = Counter::init__name(::std::string::String::from("hits"));
let d = ::std::clone::Clone::clone(&c);
d.increment__by(2i64);
/* print */ (&::rustyswift_rt::Describe(&(c))).ts_describe() … ::rustyswift_rt::ts_identical(&c, &d) …
```

The test programs show the rest in full: `linked_list` (optional links, generic class,
`CustomStringConvertible`), `observer` (a class-constrained protocol, `weak` existential, a generic
`T: P`, optional chaining, `deinit`), `counter_closures` (sharing through closures), `weak_self`
(`[weak self]`, `[unowned self]`, init phase 2, closure-typed properties), `tree` (weak parent
pointers and the `deinit` cascade), `bank_account` (two references to one object, `===`,
`ObjectIdentifier`), `shapes` (section 14), `lifetimes` (a leaking cycle, `unowned`) and
`exclusivity` (the trap).

## 21. Deviations from Swift

1. **References move** (section 8). `let b = a` moves the reference, so you write `let b = copy a`.
   Class parameters should be `borrowing`. Swift retains implicitly. This is the Rust-core premise
   applied to references, and the copy is O(1).
2. **Reading a `var` property copies the value with `Clone`.** That is O(n) for `String`/`Array`/`Dictionary`
   properties, where Swift's copy-on-write makes it O(1). Section 4.2's in-place reads remove the
   common cases. The semantics are unchanged.
3. **Lifetimes end at the end of scope**, as in Rust, not "after last use" as Swift's optimizer may
   choose. Swift does not guarantee the earlier point, so only `deinit` side-effect order can differ.
   Also, **top-level variables are locals of `main`** and are destroyed at exit with their `deinit`s.
   Swift never destroys globals. The pending tests put their objects in functions to stay faithful.
   A `for` loop over class references (an array, a set, an optional or a dictionary of them)
   does not release its objects one by one as it consumes the sequence, which would run their
   `deinit`s in the middle of the loop (#394). A variable is iterated by a copy, so its objects
   live as long as it does. Any other sequence is held by the loop until it ends
   (`ts_keep_alive`), as Swift's iterator holds the collection's buffer.
4. **Inheritance** (section 14) has the differences listed in section 11 of the proposal (no covariant subscript or property overrides, and the shapes that are still errors), except that overridden `class` members and the metatypes of hierarchies with them are now supported ([decision note](decisions/346-class-member-overrides.md)); overriding a generic `class func`, or a `class` member of a generic hierarchy, is an error ([#553](decisions/553-class-type-member-leftovers.md)).
5. **Exclusivity is always checked dynamically.** Swift diagnoses some conflicts at compile time
   (local variables, struct properties). For class properties both check at run time. RustySwift's
   message names `Class.property` and the access kinds instead of an address.
6. **`unowned(unsafe)` is checked**, like `unowned`. It traps instead of being undefined behavior.
7. **Escaping `self` from `deinit` always traps** immediately. Swift may crash later.
8. **Stored closures must be `Fn`** (`Rc<dyn Fn>`). A closure in a class property cannot mutate its
   own captured variables; it mutates a captured class object instead.
9. **Function-returned closures need a `var` binding** (`impl FnMut`). This is an existing RustySwift rule, and the tests follow it.
10. **`@derive(PartialEq, Hash)` on a class is structural.** Swift has no such derive.
11. **`Sendable` classes** must be final and immutable (Swift's rule).
12. **Generic `weak var x: T?`** works only with `T: AnyObject` written explicitly (Swift requires that too).
13. Class-constrained protocols with static `Self` requirements or associated types are rejected in v1.
14. A method named like a trait method that `Rc` implements (`clone`, `description`, …) is called
    with the path form `C::m(&x)` (section 3.2). Called through a generic, it is shadowed by the trait.
15. Memory: each object carries one extra word (the self pointer), and each `var` property one word (the borrow flag).

## 22. Implementation checklist (the lowering agent)

1. **Parser:**
   - `class` declarations with an inheritance clause;
   - `deinit`, `convenience`, `final`, `required`/`override`/`open`;
   - `weak`/`unowned` property and local modifiers;
   - capture lists with `weak`/`unowned`/`name = expr`;
   - `guard let self`;
   - `===` / `!==` (precedence of `==`);
   - optional chaining.
2. **Index:** classes, with properties (kind, type, default), inits, methods, conformances, and a `deinit` flag. Mark class-constrained protocols.
3. **`lower/ty.rs`:** the type table in section 2 (class names → `Rc<C>`, class-constrained `any P` → `Rc<dyn P>`, `AnyObject`).
4. **`lower/item.rs`:**
   - the storage struct, `Class` impl, inits (section 5), methods, `Drop`, `Display`;
   - conformance forwarders;
   - the per-protocol `Rc` blanket impl for class-constrained protocols.
5. **`lower/expr.rs`:**
   - property access (section 4) for receivers whose type is a known class. When the receiver's type is unknown and the name is a stored property of a class only, use the class table. When it is also a struct field, error "cannot tell whether `p` is a class property; annotate the type of `x`";
   - `self` in methods, init phase 2 and `deinit`;
   - identity, casts, closures with captures, optional chaining, weak stores.
6. **Diagnostics:**
   - `Rc<C>` → `C`, `Rc<dyn P>` → `any P`, `Field<T>` → `T`, `WeakRef<C>` → `C?` (weak);
   - hide `__rustyswift_self`, `__self_obj` and `__self_p` (→ `self.p`);
   - E0381 in an init → Swift's "'self' used before all stored properties are initialized";
   - `Rc<…>` cannot be sent between threads → "class instances are not `Sendable`";
   - `ObjectRef` not implemented → "expected to be an instance of a class".
7. **Tests:** (done) move `tests/pending/classes/*` into `tests/run/`. The `.swift` files are Swift (5.9+)
   programs, and their `.out` files are what Swift prints.

## 23. Implementation status

Implemented in `crates/rustyswiftc/src/lower/class.rs`, as specified above, with these differences
found while implementing:

- **Parameters.** A class-typed parameter is owned, like every RustySwift parameter, so passing a
  reference moves it. Write `borrowing` (or pass `copy x`).
- **Conformance forwarders** are blanket impls, not one per class:
  - `impl<__T: ?Sized + P> P for Rc<__T>` for a class-constrained protocol;
  - `impl<__T: ?Sized + P + Class> P for Rc<__T>` for any other protocol that a class conforms
    to. This one is emitted only when every requirement can be forwarded through `&self`: it is
    left out when a requirement is `mutating` or mentions `Self`.
- **Stored properties as witnesses.** A stored property that satisfies a property requirement
  gets a getter in the protocol impl.
- **Upcasts.** A class value flowing into a class existential (an annotated `let`, an element of
  `[any P]`, an argument) is cast with `(v) as Rc<dyn P>`.
  An Array of a class (or of a class existential) where an Array of a class existential is
  expected (`[AnyObject]`, `[any P]`; an annotation, an argument, `as`, `+=`,
  `append(contentsOf:)`) is a new Array of its elements upcast:
  `Vec::from_iter(xs.iter().map(|o| -> Rc<dyn P> { o.clone() as Rc<dyn P> }))`, as an Array of
  a subclass becomes one of its superclass.
- **Class errors from a `try`.** `Rc<C>` cannot implement `Error`, so a thrown class is a
  `ClassError(v as Rc<dyn ClassObject>)`. A `try` of a call whose error is a class object (a
  `Result<T, C>`'s `get()`, a `throws(C)` function) that passes the error on to an untyped
  `catch` or function adds `.map_err(|x| ClassError(x as Rc<dyn ClassObject>))` before `?`.
- **Failed `as!`.** It traps with `Could not cast value to 'module.C'`; Swift's message also
  names the source type.
- **Diagnostics.**
  - `Rc<C>` prints as `C`, `Field<T>` as `T`, `WeakRef<C>` as `C?` and `Unowned<C>` as `C`.
  - A use after a reference moved says "a class reference is not `Copyable`" and suggests
    `copy`.

Not implemented yet:

- `Sendable` classes as `Arc` (section 17);
- property observers declared in a class (subscripts: #235);
- `@derive` on a class;
- `weak`/`unowned` locals;
- capture initializers (`[x = expr]`);
- class-constrained protocols with static requirements, initializers, generic methods or
  associated types;
- compile-time detection of conflicting accesses (they all trap at run time).
