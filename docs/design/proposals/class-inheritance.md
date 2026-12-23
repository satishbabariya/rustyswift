# Proposal: class inheritance

**Status:** implemented (#346). Each step's decision note records where the implementation
differs from the text below:

| Step | PR | Decision note |
|---|---|---|
| 1. Index and checks | [#352](https://github.com/satishbabariya/rustyswift/pull/352) | [step 1](../decisions/346-inheritance-step1.md), [lowering check](../decisions/346-inheritance-lowering-check.md) |
| 2. Layout and dispatch | [#361](https://github.com/satishbabariya/rustyswift/pull/361) | [step 2](../decisions/346-inheritance-step2.md) |
| 3. Init rules | [#363](https://github.com/satishbabariya/rustyswift/pull/363) | [step 3](../decisions/346-inheritance-step3.md) |
| 4. Properties | [#367](https://github.com/satishbabariya/rustyswift/pull/367) | [step 4](../decisions/346-inheritance-step4.md) |
| 5. Casts and protocols | [#377](https://github.com/satishbabariya/rustyswift/pull/377), with `==`/`hash` on a base in [#386](https://github.com/satishbabariya/rustyswift/pull/386) and protocols adopted through inherited members in [#389](https://github.com/satishbabariya/rustyswift/pull/389) | [step 5](../decisions/346-inheritance-step5.md), [`Equatable`/`Hashable`](../decisions/346-class-equatable-hashable.md), [#378](../decisions/378-adopt-inherited-member.md) |
| 6. Libraries | [#381](https://github.com/satishbabariya/rustyswift/pull/381), with a library's `==` on a client's subclasses in [#390](https://github.com/satishbabariya/rustyswift/pull/390) | [step 6](../decisions/346-inheritance-step6.md), [library `==`](../decisions/346-library-class-eq.md) |
| 7. Generic classes | [#393](https://github.com/satishbabariya/rustyswift/pull/393) | [step 7](../decisions/346-inheritance-step7.md) |
| 8. Docs and cleanup | [#406](https://github.com/satishbabariya/rustyswift/pull/406) | [step 8](../decisions/346-inheritance-step8.md) |

Section 14 of [classes.md](../classes.md) now summarizes the design as implemented. What is
still an error is listed in the book ([Classes](../../book/reference/classes.md#inheritance)).

**Prototype:** the representation, the dispatch, the two-phase `init` across levels, the casts
and the `deinit` chain below were hand-lowered for an `Animal`/`Dog` hierarchy. The program
compiled with the pinned nightly (`rustc --edition 2024`) and printed what Swift prints. That
prototype is the source of the Rust excerpts in this document.

## 0. Summary

| Question | Proposal |
|---|---|
| Which classes change? | Only a **dispatch class**: a class with a subclass in the crate, or an `open` class. Every other class keeps today's lowering, byte for byte. |
| A dispatch class `B` as a type | `Rc<dyn B__Class>`: a trait object over the dispatch trait of `B` |
| A class with a superclass and no subclasses (a leaf) | `Rc<Leaf>` as today. It is final, so its calls are static. |
| Stored properties | One `B__Fields` struct per class that declares properties. The concrete storage of a class embeds its ancestors' `__Fields` side by side (`__animal`, `__dog`, …). |
| Dispatch | Per dispatch class, a trait `B__Class: Parent__Class` (the root's supertrait is `ClassObject`). Overridable members are trait methods. Their default bodies call a generic body function `B__m<S: ?Sized + B__Class>(this: &S)`. |
| `super.m()` | A direct call of the parent's body function: `Animal__speak(self)` |
| `super.init` | Designated inits in continuation form. The base init builds its `__Fields` and asks the most-derived class to allocate, so phase 2 runs top-down on the finished object, as in Swift. |
| Upcast | Unsizing (`Rc<Dog>` → `Rc<dyn Animal__Class>`) or trait upcasting (`Rc<dyn Dog__Class>` → `Rc<dyn Animal__Class>`, stable since Rust 1.86) |
| Downcast to a non-final class | A new defaulted `ClassObject::ts_cast(TypeId)`, implemented by each concrete class for its own ancestors |
| `T: Base` | `T: Base__Class + Clone`, through a generated `impl<X: ?Sized + Base__Class> Base__Class for Rc<X>` |
| Cost without inheritance | None. There is no new code, no new field, and no change to generated Rust (section 7). |
| Effort | 8 PRs (section 10) |

## 1. What Swift code needs, and what we reject today

Real Swift code uses inheritance in a few recurring shapes:
- a base class with shared stored state and overridable behaviour (`Shape`/`Circle`, `Node`/`Leaf`, `Account`/`Savings`);
- a template method: a base method that calls an overridable hook;
- `super.method()` to extend behaviour;
- `override var description`;
- a heterogeneous `[Base]` with `as?` downcasts;
- `UIKit`-style subclassing of a library's `open` class (here: a RustySwift library).

Today every class is final, and `class D: B`, `override` and `super` are errors (classes.md
section 14). That section names the blocking problem: "knowing, at each use, which static class
type an expression has". Since it was written:
- `type_of` (tyenv) types constructed values, their generic arguments (#327), overloaded calls
  (#266, #301) and closure literals (#317);
- upcasts into class existentials are already emitted at coercion sites (classes.md section 23,
  "Upcasts").

The design below needs a static class type only where Swift's own semantics depend on it:
- upcasts at coercion sites;
- `super`;
- `as?` targets.

Everything else goes through traits that rustc resolves by type: method calls, property access,
generic code. That follows the REVIEW lesson ("each type-directed decision must be a trait the
solver resolves, or an error").

## 2. Representation

### 2.1 Classes involved

For each class, the index records:
- its superclass: the first entry of the inheritance clause, when the index knows it as a class;
- its subclasses in the crate;
- `final` / `open`;
- its members' `override`, `final`, `required`.

These kinds follow from that:

| Kind | Definition | Type position | Storage |
|---|---|---|---|
| plain | no superclass, no subclass, not `open` | `Rc<C>` (unchanged) | unchanged |
| dispatch | has a subclass in the crate, or is `open` | `Rc<dyn C__Class>` | `C__Fields` + concrete `C` (if instantiable) |
| leaf | has a superclass, no subclass, not `open` | `Rc<C>` | concrete `C` embedding its ancestors' `__Fields` |

A `final class` is never a dispatch class. A non-final class whose subclasses are all in other
crates must be `open` for those subclasses to exist (Swift's rule). So in a single crate,
whether a class dispatches is a whole-module fact, the same fact Swift's whole-module optimization
uses to devirtualize.

### 2.2 Layout

```swift
class Animal {
    let name: String
    var legs = 4
    init(name: String) { self.name = name }
    func speak() -> String { "..." }
    func intro() -> String { "\(name) says \(speak())" }
}
class Dog: Animal {
    var tricks = 0
    override init(name: String) { tricks = 1; super.init(name: name); tricks += 1 }
    override func speak() -> String { "woof x\(tricks) (super: \(super.speak()))" }
    func fetch() -> String { "fetched" }
}
final class Puppy: Dog { … }
```
```rust
pub struct Animal__Fields { name: String, legs: ::rustyswift_rt::Field<i64> }   // declared properties
pub struct Dog__Fields { tricks: ::rustyswift_rt::Field<i64> }

// concrete storage, one per instantiable class: its own fields after its ancestors'
pub struct Animal { __rustyswift_self: SelfRef<Animal>, __animal: Animal__Fields }
pub struct Dog    { __rustyswift_self: SelfRef<Dog>,    __animal: Animal__Fields, __dog: Dog__Fields }
pub struct Puppy  { __rustyswift_self: SelfRef<Puppy>,  __animal: Animal__Fields, __dog: Dog__Fields, __puppy: Puppy__Fields }
```
- **Flat composition.** The storage nests no structs inside structs, and has no `repr(C)` prefix
  layout and no `unsafe`.
- **Property access.** A property is reached through its declaring class's accessor,
  `__animal()`, which is a trait method (2.3). On a concrete receiver it inlines to a field access.
- **Exclusivity.** `Field` semantics are unchanged: the access name stays
  `"Animal.legs"`, after the declaring class.
- **Object size.** An object has the same size as the flat struct Swift would lay out. The only
  extra is the existing self pointer, one per object, not one per level.
- **Plain classes** are untouched: their storage is `struct C { __rustyswift_self, fields… }` as
  today. A plain class that gains a subclass changes kind in that compilation only (2.1).

### 2.3 Dispatch traits

```rust
pub trait Animal__Class: ::rustyswift_rt::ClassObject {
    fn __animal(&self) -> &Animal__Fields;                  // property accessor
    fn __self_animal(&self) -> Rc<dyn Animal__Class>;       // `self` as a value
    fn speak(&self) -> String { Animal__speak(self) }       // overridable members:
    fn intro(&self) -> String { Animal__intro(self) }       //   default = the class's own body
}
pub fn Animal__speak<S: ?Sized + Animal__Class>(this: &S) -> String { "...".into() }
pub fn Animal__intro<S: ?Sized + Animal__Class>(this: &S) -> String {
    /* "\(name) says \(speak())" */ format!("{} says {}", this.__animal().name, this.speak())  // virtual
}

pub trait Dog__Class: Animal__Class {
    fn __dog(&self) -> &Dog__Fields;
    fn fetch(&self) -> String { Dog__fetch(self) }
}
pub fn Dog__speak<S: ?Sized + Dog__Class>(this: &S) -> String { /* … */ Animal__speak(this) /* super.speak() */ }

impl Animal__Class for Dog {
    fn __animal(&self) -> &Animal__Fields { &self.__animal }
    fn __self_animal(&self) -> Rc<dyn Animal__Class> { self.__rustyswift_self.get() }
    fn speak(&self) -> String { Dog__speak(self) }          // the override
}
impl Dog__Class for Dog { fn __dog(&self) -> &Dog__Fields { &self.__dog } }
```

**Why one trait per dispatch class, not one per root.** One trait per root would have to declare
every subclass's new methods. A `Dog`-only method (`fetch`) would then need a body on `Cat` (a
trap), and the static type `Dog` would have no Rust type of its own. With one trait per class:
- `Rc<dyn Dog__Class>` is exactly "a `Dog` or a subclass of it";
- the supertrait chain is the class chain;
- trait upcasting is the upcast.

The root's trait is the only one with `ClassObject` as its supertrait.

**Member bodies are generic functions** over `S: ?Sized + B__Class`. They are monomorphized for
each concrete class, so:
- a call from one member to another on the same object is a trait call: dynamic, as in Swift;
- that call is devirtualized by LLVM when `S` is concrete;
- the `?Sized` bound lets the same body run on `dyn` receivers.

**Which members go into the trait:** every instance method, computed property, subscript and
overridable stored-property accessor of a dispatch class, unless it is `final`. A `final` member,
and every member of a leaf or plain class, stays an inherent method on the concrete storage, as
today. A non-`final` member that nothing overrides is still a trait method with only its default
body. That is one vtable slot. Section 7 explains why it is not made non-virtual.

### 2.4 Types in type position

| Swift | Rust |
|---|---|
| `Animal` (dispatch) | `Rc<dyn Animal__Class>` |
| `Puppy` (leaf), `Counter` (plain) | `Rc<Puppy>`, `Rc<Counter>` (as today) |
| `Animal?`, `[Animal]`, `[K: Animal]` | `Option<Rc<dyn Animal__Class>>`, `Vec<…>`, `HashMap<K, …>` |
| `weak var a: Animal?` | `Field<WeakRef<dyn Animal__Class>>` (`WeakRef<T: ?Sized>` exists) |
| `borrowing Animal` parameter | `&dyn Animal__Class` (2.5) |
| `Self` in a dispatch class's member | the body function's `S` (as a value: `this.__self_animal()`) |
| `AnyObject` | `Rc<dyn ClassObject>` (unchanged) |

### 2.5 `self`, receivers and borrowing parameters

- **`self` in a member body** is `this: &S`.
- **`self` as a value** is `this.__self_animal()`. Its type is `Rc<dyn Animal__Class>`, the
  static type of `self` in Swift. In a leaf class it is `self.__rustyswift_self.get()`, as today.
- **A `borrowing Animal` parameter** is `&dyn Animal__Class`, not `&Rc<dyn Animal__Class>`.
  `&Rc<Dog>` cannot coerce to `&Rc<dyn …>`, but `&*dog` coerces to `&dyn Animal__Class`. So the
  argument is lowered as `&*x`, which covers `Rc<Dog>`, `Rc<dyn Dog__Class>` and
  `Rc<dyn Animal__Class>` alike. Inside the function, `self`-as-value is recovered through
  `__self_animal()`.
- **An owned `Animal` parameter** is `Rc<dyn Animal__Class>`: the argument moves and is upcast
  (section 4).

## 3. Members

### 3.1 Methods, `override`, `super`, `final`

| Swift | Rust |
|---|---|
| `func m()` in dispatch class `B` | trait method `fn m(&self)` with default `B__m(self)`, plus `pub fn B__m<S: ?Sized + B__Class>(this: &S)` |
| `override func m()` in `D` | `fn m(&self) { D__m(self) }` in **every** concrete class's `impl B__Class` whose nearest declaration of `m` is `D`'s |
| `super.m(a)` in `D` | `P__m(this, a)`, where `P` is the nearest ancestor of `D` that declares `m` |
| `final func m()` | inherent `fn m(&self)` on each concrete storage, from one generic body (not in the trait) |
| `final class` | not a dispatch class; `final` on a member of a non-dispatch class is a no-op, as today |
| `override` without an overridden member, a missing `override`, overriding a `final` member | Swift's errors ("method does not override any method from its superclass", "overriding declaration requires an 'override' keyword", "instance method overrides a 'final' instance method") |

- **Each concrete class implements every ancestor trait.** In each impl it lists only the
  methods whose nearest declaration is not that trait's own default.
- **Overloads (#266)** keep their hashed names in the trait. An override must have the same
  signature, so it has the same hash.
- **Covariant overrides** (#350, implemented after the steps): an override returning a subclass
  of the overridden method's return type, or narrowing an optional. The slot keeps the
  overridden signature and converts the body's result; a class with subclasses gets a typed
  slot (`copy__Dog`). A call on a receiver of static type `Dog` uses that typed slot, or a leaf's
  body, so its result is a `Dog` ([decision note](../decisions/350-covariant-overrides.md)).

### 3.2 Properties

- **Stored properties** live in the declaring class's `__Fields`. On a receiver `x` of static
  class type `T`, the access is:
  - `x.__animal().legs.get("Animal.legs")` when `T` is a dispatch class (the accessor is a trait method);
  - `x.__animal.legs.get(…)` when `T` is concrete.

  All of section 4 of classes.md (reads, `modify`, hoisting, in-place projections) applies to the
  `Field` unchanged.
- **Computed properties** of a dispatch class are trait methods (`fn area(&self) -> f64`, setter
  `__set_area`) with the same default and override rules as methods.
- **Overriding a stored property** (with a computed getter and setter, or with observers:
  `override var name: String { didSet { … } }`) makes that property **virtual** in its declaring
  class's trait:
  - the trait gets `fn __get_name(&self) -> String` and `fn __set_name(&self, v: String)`, whose
    defaults read or write the field;
  - every access through the hierarchy then goes through them;
  - `x.name += "!"` on a virtual property is get, modify a temporary, set. That is Swift's
    semantics for a property with observers or a computed override (no in-place access);
  - `super.name` in the override reads the field directly (`Animal__get_name(this)`).

  A stored property that nothing overrides keeps the direct `Field` access.
- **`lazy` and stored `class var`** remain unsupported, as for every class today.

### 3.3 Static members

- `static func`, `static var` and `static let` are unchanged: associated items of the declaring
  storage, and not inherited as trait members.
- In Swift, `Dog.staticOfAnimal()` names the inherited static. We lower it to
  `Animal::staticOfAnimal()`, through the index's member lookup along the chain.
- `class func` and `class var` that are **overridden** are rejected (section 11). Dispatching
  them needs metatypes (`type(of: x).make()`), which RustySwift does not have. A `class func` that no
  subclass overrides is a `static func`, as today. (Since implemented with a metatype trait per
  class: [decision note](../decisions/346-class-member-overrides.md).)

## 4. Initialization

Swift's rules, by section:
- **Two-phase init:**
  - a designated init sets its own stored properties, then calls `super.init`;
  - only after the whole chain has set its properties may `self` be used;
  - phase 2 then runs top-down, base first.
- **Delegation:** a convenience init delegates across (`self.init`); a designated init
  delegates up (`super.init`).
- **Init inheritance:**
  1. a subclass that defines no designated init (and whose new properties all have defaults)
     inherits all designated inits;
  2. a subclass that has all designated inits (defined or inherited) inherits all convenience
     inits.
- **Required inits:** a `required init` must be provided (or inherited) by every subclass.

### 4.1 Designated inits: continuation form

A dispatch class's designated init is lowered twice:
- a **part** function, which sets this level's properties, delegates up, and lets the caller
  allocate;
- a **constructor**, which allocates this class itself.

```rust
impl Animal {
    pub fn __init__name<S: Animal__Class>(name: String, alloc_: impl FnOnce(Animal__Fields) -> Rc<S>) -> Rc<S> {
        let __self_name = name;                                               // phase 1 (as today)
        let __self_obj = alloc_(Animal__Fields { name: __self_name, legs: Field::new(4) });
        /* phase 2: `self` is `__self_obj: Rc<S>`; calls dispatch to the subclass */
        __self_obj
    }
    pub fn init__name(name: String) -> Rc<Animal> {                           // `Animal(name:)`
        Self::__init__name(name, |a| ::rustyswift_rt::alloc(|this| Animal { __rustyswift_self: this, __animal: a }))
    }
}
impl Dog {
    pub fn __init__name<S: Dog__Class>(name: String, alloc_: impl FnOnce(Animal__Fields, Dog__Fields) -> Rc<S>) -> Rc<S> {
        let __self_tricks = 1;                                                // phase 1: own properties
        let __self_obj = Animal::__init__name(name, |a| alloc_(a, Dog__Fields { tricks: Field::new(__self_tricks) })); // super.init
        __self_obj.__dog().tricks.modify("Dog.tricks", |p| *p += 1);         // phase 2
        __self_obj
    }
    pub fn init__name(name: String) -> Rc<Dog> {
        Self::__init__name(name, |a, d| ::rustyswift_rt::alloc(|this| Dog { __rustyswift_self: this, __animal: a, __dog: d }))
    }
}
```

**Why it is right:**
- **The object exists once.** It is allocated by the innermost `super.init` (the root's part
  function), through the chain of `alloc_` closures. Each closure adds one level's `__Fields`.
- **Phase-2 order.** Each level's phase 2 runs after its part function returns. That is the
  root's first, then each subclass's: Swift's top-down order. During the root's phase 2 the
  object is complete, and calls dispatch to the subclass's overrides, as in Swift. The prototype
  prints `Animal phase 2 sees woof x1`.
- **No extra cost.** No closure is stored or boxed (`impl FnOnce`, monomorphized), and nothing
  is allocated twice.
- **Phase 1 is today's algorithm** (classes.md 5.1), with one more rule. In a designated init of
  a subclass, `super.init(…)` is the allocation point: the statements before it must be
  phase-1-safe, and must not read inherited properties. Otherwise it is Swift's "'self' used
  before 'super.init' call", or "property 'self.x' not initialized at super.init call" (that
  one is rustc's E0381 on the local, rewritten).
- **Implicit `super.init()`.** When a designated init has no `super.init` and the superclass
  has a zero-argument designated init, the call is inserted at the end of the body, as Swift
  does.
- **Failable and throwing inits.** The closure and the result become `Option<Rc<S>>` or
  `Result<Rc<S>, E>`. A failing `super.init` returns before allocation, so no object and no
  `deinit`, as in Swift. A failure in phase 2 drops the object.

A **leaf** class's designated init is its constructor alone: the body, with `super.init(…)`
lowered as the parent's part function and an `alloc_` closure that builds the leaf's storage.

### 4.2 Convenience, inherited and required inits

- **Convenience inits** are lowered as today (classes.md 5.3): `Self::init__x(…)`, returning
  `Rc<Self>`. In a dispatch class a convenience init is inherited by subclasses (rule 2). The
  subclass gets a generated copy of it in its own `impl`, whose `self.init(…)` names the
  subclass's designated init. Swift does the same: the inherited convenience init runs with the
  subclass's dynamic `Self`.
- **Inherited designated inits** (rule 1) are generated forwarders. `Dog`'s part function calls
  `Animal::__init__name` with the extended `alloc_` closure, and its constructor allocates a
  `Dog`, with `Dog`'s property defaults applied.
- **`required init`** is checked statically (every subclass provides or inherits it, else
  Swift's "'required' modifier must be present on all overrides of a required initializer").
  It has no runtime role, because the only Swift use that needs it, constructing through a
  metatype, is rejected (section 11).
- **`override init`** is required when a subclass's designated init matches a superclass
  designated init's signature (Swift's rule). Init overloads by type (#326) keep their hashed
  names across levels.

### 4.3 `deinit`

Only concrete storages implement `Drop`. `Drop for Dog` runs `Dog`'s `deinit` body, then
`Animal`'s, then Rust drops the fields:

```rust
impl Drop for Dog { fn drop(&mut self) { Dog__deinit(&*self); Animal__deinit(&*self); } }
```

`B__deinit<S: ?Sized + B__Class>(this: &S)` is emitted only for classes that declare a `deinit`.
Swift's order is the same: subclass body, superclass body, then the properties are released.
`self` escaping from any level's `deinit` traps, as today.

## 5. Casts, identity, protocols, generics

### 5.1 Upcasts

| From | To | Rust |
|---|---|---|
| `Rc<Dog>` (leaf or concrete constructor result) | `Animal` | `(x) as Rc<dyn Animal__Class>`: unsizing |
| `Rc<dyn Dog__Class>` | `Animal` | `(x) as Rc<dyn Animal__Class>`: trait upcasting, stable since Rust 1.86 |
| any class | `AnyObject` | `(x) as Rc<dyn ClassObject>`: unsizing or upcasting |
| any class conforming to `P: AnyObject` | `any P` | as today (classes.md 12.2), plus 5.3 |

- **Where casts are emitted.** At the coercion sites the lowering already handles for
  protocol existentials (section 23, "Upcasts"): annotated `let`s, arguments, returns, array and
  dictionary literals, `?:` branches, and stores into properties. The expected type comes from
  the annotation, the parameter, the return type or the property.
- **Without an expected type**, Swift computes a join (`let xs = [Dog(), Cat()]` is
  `[Animal]`). `type_of` gets the class join: the nearest common ancestor, which is a walk up the
  superclass chain. The literal is lowered against it.
- **No join exists** (two unrelated classes): Swift's error, "heterogeneous collection literal
  could only be inferred to '[AnyObject]'; add explicit type annotation".
- **A missed site** is an E0308 mismatch between `Rc<Dog>` and `Rc<dyn Animal__Class>`. The
  rewriter reports it in Swift's words ("cannot convert value of type 'Dog' to specified type
  'Animal'") with a note to annotate. So a gap in `type_of` gives a diagnostic, never a wrong
  program.

### 5.2 Downcasts: `as?`, `as!`, `is`

- **Target a leaf or plain class:** today's `ts_downcast::<C, _>(&x)` (an `Any` downcast to the
  concrete type) is exact, because nothing derives from `C`.
- **Target a dispatch class `D`:** "is `x` a `D` or a subclass of `D`" cannot be an `Any`
  downcast, because the concrete type is unknown. The runtime gets a defaulted method and a
  generic function:
  ```rust
  pub trait ClassObject: Any {
      …
      /// `self` as `Rc<T>` boxed, where `TypeId::of::<T>()` is `target` and `T` is the dispatch
      /// trait object of one of this class's ancestors (`dyn Dog__Class`); `None` otherwise.
      fn ts_cast(self: Rc<Self>, _target: TypeId) -> Option<Box<dyn Any>> { None }
  }
  pub fn ts_downcast_dyn<T: ?Sized + 'static, U: ?Sized + ClassObject>(o: &Rc<U>) -> Option<Rc<T>>
  ```
  Each concrete class of a hierarchy overrides `ts_cast` with one `if` per dispatch ancestor,
  including ancestors from other crates (each class knows its own chain):
  ```rust
  if t == TypeId::of::<dyn Dog__Class>() { return Some(Box::new(self as Rc<dyn Dog__Class>)) }
  ```
  - `x as? Dog` → `ts_downcast_dyn::<dyn Dog__Class, _>(&x)`;
  - `is` → `.is_some()`;
  - `as!` → the unwrap with today's trap message.
  - **Cost:** one small `Box` per downcast to a non-final class. The source may be
    `Rc<dyn Animal__Class>`, `AnyObject` or `any P`.
- **Swift's warnings.** `x as? Animal` where `x: Dog` statically is an upcast; Swift warns
  "conditional cast from 'Dog' to 'Animal' always succeeds". We do the same and lower it as an
  upcast.

### 5.3 Identity and `AnyObject`

- `===` and `ObjectIdentifier` already compare thin data addresses (`ObjectRef` uses
  `Rc::as_ptr` cast to an address). So a `Rc<Dog>` and its upcast `Rc<dyn Animal__Class>` are
  identical. The prototype checks it.
- `AnyObject` is `Rc<dyn ClassObject>`, reached by upcasting. Printing goes through
  `ClassObject::ts_object_description`, which is the dynamic class's: `main.Dog`, or its
  `description` override.

### 5.4 Protocols

- **`class Animal: P`.** Subclasses inherit the conformance. Two cases, by kind of protocol:
  - **`P` class-constrained** (classes.md 12.2: `impl P for C` on the storage, plus the
    `Rc<__T>` blanket): `P` becomes a supertrait of `Animal__Class`. Then:
    - every concrete class of the hierarchy implements `P`, by forwarding to its
      `Animal__Class` methods, which dispatch;
    - `dyn Animal__Class: P` holds, so `Rc<dyn Animal__Class>` upcasts to `Rc<dyn P>`;
    - the blanket makes `Rc<dyn Animal__Class>: P` for generics.
  - **`P` not class-constrained** (the `impl<__T: ?Sized + P + Class> P for Rc<__T>` forwarder
    of section 23): `dyn Animal__Class` is not `Class`. So `Animal` gets
    `impl P for dyn Animal__Class { … }`, forwarding through the trait. A `Dog` leaf (`Rc<Dog>`)
    keeps the existing blanket through `impl P for Dog`.
- **A subclass adds a conformance** (`class Dog: Animal, Q`): `Q` is implemented on `Dog`'s
  storage and, if `Dog` is a dispatch class, becomes a supertrait of `Dog__Class`.
- **A protocol requirement witnessed by an overridable method** dispatches. The forwarder calls
  the trait method, so `(dog as any P).m()` runs `Dog`'s override, as in Swift.

### 5.5 Generics: `T: Animal`

For each dispatch class, the lowering emits the same kind of blanket as for class-constrained
protocols:

```rust
impl<X: ?Sized + Animal__Class> Animal__Class for Rc<X> { /* every member forwards to (**self) */ }
```

So `func loudest<T: Animal>(_ xs: [T])` lowers to `fn loudest<T: Animal__Class + Clone + 'static>`.
Methods and properties on `x: T` resolve through the trait, by rustc. The prototype calls it with
both `[Rc<dyn Animal__Class>]` and `[Rc<Dog>]`.

A leaf or plain class as a bound (`T: Puppy`) is legal Swift, but it only admits `Puppy` itself.
It is lowered as a concrete-type bound, `T = Rc<Puppy>`, or rejected with a note. Swift code
almost never writes it.

## 6. Move semantics, actors, modules

### 6.1 Moves and `copy`

Nothing changes in kind:
- a reference held in a local moves (`let a: Animal = dog` moves `dog` into the upcast);
- `copy x` is `Rc::clone`, for a fat pointer as well;
- reading a property copies.

The upcast happens on the moved value, so it costs nothing at run time. A use-after-move of an
upcast source gets today's diagnostic ("a class reference is not `Copyable`", suggesting `copy`).
A `borrowing Animal` parameter takes `&dyn Animal__Class`, so passing a `Dog` borrows it and
moves nothing (2.5).

### 6.2 Actors

Swift does not allow actor inheritance ("actor types do not support inheritance"). An actor
stays a plain class with the isolation checks of `lower/actor.rs`. `actor A: B`, where `B` is a
class or an actor, keeps an error, reworded to Swift's.

`Sendable` (Arc) classes are final by Swift's own rule, so they are unaffected.

### 6.3 Cross-module subclassing (libraries)

- **`open class B`** in a library is a dispatch class even with no subclass in the library.
  The library exports:
  - `pub trait B__Class`;
  - `pub struct B__Fields` (fields private: only the library's code touches them);
  - the part functions `B::__init__…` (pub, `#[doc(hidden)]`);
  - the body functions `B__m`;
  - the `Rc<X>` blanket.
- **The interface** (`lib<name>.rustyswiftmodule`) already carries the class text, including
  `open`, `override` and member bodies (module.rs). A client rebuilds the same kinds and names
  from it, as it does for overload hashes (#301).
- **A client subclass `class Mine: B`** gets:
  - a concrete storage embedding `B__Fields` (an opaque value it only stores and hands back
    through `__b()`);
  - `impl B__Class for Mine` (orphan-legal: the type is local);
  - its init calls the library's part function.
- **`public` but not `open`.** In Swift a `public` class that is not `open` cannot be subclassed
  outside its module, and its non-`open` members cannot be overridden. The client checks this
  with Swift's errors ("cannot inherit from non-open class 'B' outside of its defining module").
  Rust cannot seal a single trait method, so the guarantee is RustySwift's, not rustc's. RustySwift is
  the only producer of these impls.
- **Changing a class from `public` to `open`** changes its Rust type (`Rc<B>` to
  `Rc<dyn B__Class>`). That is an interface change, and clients rebuild against the new
  interface, which they already do for every change.

## 7. Cost on code that does not use inheritance: zero

- **Generated Rust.** A plain class (the only kind in every program today) lowers exactly as
  now: same storage, same `impl`s, same forwarders, same call and property syntax. The kinds of
  2.1 are decided from the index before lowering, and a plain class takes the existing path.
- **Acceptance test.** Lower every program in `tests/run`, `tests/conformance` and the docs
  tests with and without the change (`dump_ast`, `main.rs`), and require identical text. This is
  the first step's CI check (section 10).
- **Runtime.** The only runtime change is the defaulted `ClassObject::ts_cast`:
  - no field is added to any object;
  - no generated code changes;
  - no call site changes;
  - it adds one vtable entry to `dyn ClassObject` and `dyn P: ClassObject` vtables, a few bytes
    of static data per class.

  If even that is unwanted, `ts_cast` can live in a separate `Subclassable` trait implemented
  only by hierarchy members. Then `AnyObject as? D` (`D` non-final) needs `AnyObject` to reach
  it through an `Any` downcast first, which is uglier. I recommend the defaulted method.
- **Inside a hierarchy**, the costs are the ones Swift pays for non-final classes:
  - 16-byte (fat) references for dispatch types;
  - an indirect call per overridable member call on a `dyn` receiver;
  - a property access through the accessor, which inlines when the receiver is concrete.
- **Not made non-virtual:** a non-`final` member that nothing overrides. Making it inherent
  would need a separate calling form on `dyn` receivers (a free function call instead of method
  syntax), which hurts readability (section 8) for a gain LLVM often recovers. Mark it `final`
  to get a static call, as in Swift.

## 8. Readability of the generated Rust

The generated Rust is what a Rust programmer would write to emulate inheritance:
- a fields struct per level;
- a trait per class with default methods;
- trait upcasting;
- generic body functions.

There is no `unsafe`, no layout trick and no `Any` in normal dispatch, only in downcasts. Names
follow the existing `__` convention (`Animal__Class`, `Animal__Fields`, `Animal__speak`,
`__animal()`). The emitted items get `#[allow(non_camel_case_types, non_snake_case)]`, as other
generated items do.

The diagnostics rewriter maps:

| Rust | Swift words |
|---|---|
| `Rc<dyn Animal__Class>`, `dyn Animal__Class`, `&dyn Animal__Class` | `Animal` |
| `Animal__Fields`, `__animal()`, `__self_animal()` | hidden; `self.p` |
| `Animal__speak` (a body function in a backtrace or note) | `Animal.speak` |
| E0277 "`Rc<Cat>: Dog__Class` is not satisfied" | "cannot convert value of type 'Cat' to expected argument type 'Dog'" |
| E0308 `Rc<Dog>` vs `Rc<dyn Animal__Class>` at a site that was missed | "cannot convert value of type 'Dog' to specified type 'Animal'" with a note to annotate |

## 9. The rustc API boundary

- **Output.** Everything is `rustc_ast` built through `rb`, as today: structs, traits with
  default methods and supertraits, generic functions, `impl` blocks, `as` casts and closures.
- **No new nightly feature.** The proposal uses trait upcasting (stable since 1.86), unsizing
  coercions, `TypeId::of::<dyn Trait>()`, `Rc::new_cyclic` and `self: Rc<Self>` receivers. All
  are stable.
- **No new rustc query.** The lowering never asks rustc for types. Every type-directed decision
  (2.1 kinds, upcast sites, `super` targets, `as?` targets) comes from the index and `type_of`.
  Where those do not know, the result is a trait call that rustc resolves, or a mismatch the
  rewriter words in Swift terms (5.1). The rule from REVIEW.md holds: no guessing.
- **`ide.rs` / LSP.** Hover types print the Swift class name (`Animal`) through the same
  rewriting. Go-to-definition of an override's `super.m` goes to the parent's declaration
  (index data).

## 10. Plan: PR-sized steps

Each step lands with run and fail tests, and the doc update in the same PR. Steps 2 to 6 grow one
`tests/run/inheritance_*` family. The Swift programs are checked against `swift` output, as
the class tests were.

| # | Step | Size |
|---|---|---|
| 1 | **Index and checks.** Superclass links, kinds (2.1), `override`/`final`/`required`/`open` bookkeeping, and Swift's declaration errors: missing or extraneous `override`, overriding `final`, cycles, inheriting from a non-class. Inheritance stays rejected at the end of the step. **CI check:** byte-identical lowering for plain classes (section 7). | S |
| 2 | **Layout and dispatch.** `__Fields`, concrete storages, dispatch traits, body functions, `super.m()`, property access through accessors, upcasts at coercion sites, class join for literals, `self` as a value, `borrowing` base parameters, diagnostics rewrites. Designated inits in continuation form with `super.init` (failable and throwing included). The first runnable hierarchies. | L |
| 3 | **Init rules.** Implicit `super.init()`, inherited designated and convenience inits (rules 1 and 2), `required`, `override init`, init overloads by type across levels. | M |
| 4 | **Properties.** Overridden computed properties, stored properties overridden with observers or with a computed getter and setter (virtual accessors), `super.p`, subscripts, `final` members, statics through the chain. | M |
| 5 | **Casts and protocols.** `ts_cast` / `ts_downcast_dyn`, `as?`/`as!`/`is` to dispatch classes, `AnyObject`, inherited conformances (both protocol kinds), `T: Base` blankets, `deinit` chains, printing (`main.Dog`, `description` overrides), `==`/`hash` declared on a base. | M |
| 6 | **Libraries.** `open` across modules: exported traits, fields and part functions, client subclasses, the `public`-not-`open` checks, a `tests/modules` package with a library base and a client subclass. | M |
| 7 | **Generic classes in hierarchies.** `class Box<T>: Base`, `class IntBox: Box<Int>`, `class Sub<T>: Box<T>` (generic dispatch traits `Box__Class<T>`). Split out because generic supertraits multiply the impl shapes. | M |
| 8 | **Docs and cleanup.** Replace classes.md section 14 and update the book chapter and differences-from-swift. A robustness sweep (ICE corpus) over the new feature. | S |

S is a day-sized PR, M a few days, and L about a week. Steps 1 and 2 already give most of
real-world inheritance: base state, overrides, `super`, and `[Base]`. Steps 3 to 6 are
independent of each other after 2.

## 11. Still rejected

| Feature | Why |
|---|---|
| Metatypes as values: `type(of: x)`, `T.Type` parameters, `x.dynamicType.init()`, constructing through a `required init` | RustySwift has no metatypes. `required` is checked but has no runtime use. (Since implemented for class hierarchies with overridable type members: [decision note](../decisions/346-class-member-overrides.md).) |
| Overridden `class func` / `class var` | dispatch on a metatype; same reason. `static` members work. (Since implemented: same note.) |
| Covariant subscript and property overrides | a Rust trait method has one signature. Methods are covariant (#350, section 3.1). |
| Overriding a stored property with another stored property | Swift rejects it too |
| Actor inheritance; inheriting from a `Sendable` (Arc) class | Swift rejects the first. The second would need `Arc<dyn …>` hierarchies, left out until there is demand. |
| Inheriting from standard library or Foundation classes (`NSObject`, …) | none exist in RustySwift's runtime |
| `dynamic`, `@objc`, `@NSManaged`, KVO, method swizzling | Objective-C runtime features |
| `unowned(unsafe)` across a hierarchy | still checked, as today |
| Subclassing a class whose superclass is plain in another crate and not `open` | Swift's rule (6.3) |

## 12. Alternatives considered

- **A. One vtable trait per root class.** Rejected (2.3). Subclass-only members would need
  trapping bodies in sibling classes, and an intermediate static type (`Dog`) would have no Rust
  type.
- **B. Closed enum of subclasses** (`enum Animal__Any { Animal(Rc<Animal>), Dog(Rc<Dog>), … }`
  and a `match` per call). It needs no trait objects, and the downcast is a `match`. Rejected:
  - it breaks with cross-module subclassing (a library cannot list its clients' classes);
  - every call is a `match` over every class in the hierarchy, which grows with the hierarchy;
  - upcasting from an intermediate class needs a second enum per level.
- **C. Hand-built vtables:** a `&'static AnimalVTable` of function pointers in a `repr(C)`
  prefix of every object, with pointer casts for upcasts. This is Swift's own runtime layout,
  with 8-byte references everywhere. Rejected:
  - it needs `unsafe` pointer casts between prefix-compatible structs;
  - it gives up rustc's checking of overrides;
  - the generated Rust is unreadable;
  - the 8-byte saving does not justify those.
- **D. Composition only** (status quo: protocols, extensions and a component class). It stays
  the recommended style in the book, but it is a rewrite of real Swift code, which is what this
  proposal is meant to avoid.
- **E. `Rc<RefCell<dyn …>>` per hierarchy.** It is a whole-object borrow, already rejected for
  classes (classes.md 1.A).

## 13. Open questions for review

1. **`ts_cast` on `ClassObject`.** Should it be a defaulted method on `ClassObject` (one vtable
   slot for every class) or a separate trait (7)? I recommend the defaulted method.
2. **Untouched members.** Should non-`final` members that nothing overrides stay virtual (7)?
   The alternative is whole-module devirtualization, which makes calls on `dyn` receivers use a
   free-function form.
3. **Step 7 (generic hierarchies).** Is it needed in the first round? Real code mixes generics
   and inheritance less often than either alone.
4. **The book's guidance.** Once inheritance exists, should the book keep recommending
   protocols and composition first (Swift's own guidance), and present inheritance as supported
   for porting existing code?
