# Overridden type members and metatypes (#346)

Swift dispatches a `class func`, a computed `class var` and a `required init` on a metatype: the
class a call names (`Sub.make()`), the class an inherited type member was called on (`Self.make()`
inside it), an object's class (`type(of: obj).make()`, `Self` in an instance method) or a metatype
value (`let t: Base.Type = Sub.self; t.make()`, `t.init()`). Before this change, overriding a
`class` member was an error and `Base.Type` was a unit value that could only be printed.

## Decision

A class hierarchy *has metatypes* (`inherit::Hierarchy::meta`) when it is not generic, its root
has subclasses or is `open`, and one of its classes declares a `class func`, a computed
`class var` that is not `final`, or a `required init`, or its root is `open`. (An `open` root
always has them, so that a library and its clients agree whatever classes either adds.) Such a
hierarchy is lowered with one trait object per class for its metatype; every other program
lowers as before (`tests/lowering/same_as_base.sh`).

For each class `C` of such a hierarchy (`lower/meta.rs`):

| Swift | Rust |
|---|---|
| the metatype of `C` | `struct C__Type;`, implementing `A__Meta` for each class `A` of `C`'s chain |
| its overridable type members | `trait C__Meta: P__Meta` (root: `: ::rustyswift_rt::ClassMeta`), one slot per member `C` introduces, `fn make(&self) -> String`, and one per `required init`, `fn __init_C_init(&self) -> Rc<dyn C__Class>` |
| a type member's body | `fn __C__make(__meta: &'static dyn C__Meta) -> String` in `impl C`; `Self.m()`, `self.m()`, a bare `m()` and `self` in it go through `__meta` |
| `C::make()` (the old name) | kept: `C__Meta::make(&C__Type)`, for a call that does not name the metatype (a function value, a client unaware of the metatype) |
| `C.Type` | `::rustyswift_rt::ClassType<dyn C__Meta>`: a `&'static dyn C__Meta` that coerces (`CoerceUnsized`), prints the class's name and compares by class |
| `Sub.self` | `ClassType(&Sub__Type)` |
| an object's class | `fn __meta_C(&self) -> &'static dyn C__Meta` in `C__Class`, `{ &X__Type }` for each concrete `X` |
| `Sub.make()`, `t.make()` | `Base__Meta::make(&Sub__Type)`, `Base__Meta::make(t.0)`: the slot, which runs the nearest body (`impl Base__Meta for Sub__Type { fn make(&self) -> String { Sub::__Sub__make(&Sub__Type) } }`) |
| a `static` or `final` member | no slot: `Base::__Base__count(&Sub__Type)`, its body still sees `Self` as the class called on |
| `super.make()` in a type member | the superclass's body with the same metatype: `Base::__Base__make(__meta)` |
| `t.init()`, `Self()` in a class method | the initializer's slot, `Base__Meta::__init_Base_init(t.0)` |
| `Triangle.count = 3` (a `class var` with a setter) | `Shape__Meta::ts_set_count(&Triangle__Type, 3)` |

`redirect_statics` (`inherit.rs`) no longer rewrites `Sub.make()` to `Base.make()` for these
members: the lowering needs the class named.

Checks (`inherit::check_members`), with Swift's messages: overriding a `static` member
(`cannot override static method` / `property`), a `final class` one (`class method overrides a
'final' class method`), and a missing `override`. `override static` overrides a `class` member
and is final from there on. `open class func` / `open class var` are allowed. Constructing
through a metatype without a `required init`: `constructing an object of class type 'Base' with
a metatype value must use a 'required' initializer`.

## Libraries

A library's `open` class exports `C__Meta`, `C__Type` and the bodies (`#[doc(hidden)]`). A
client's subclass implements the library's metatype traits as a subclass in the library would
(`extern_meta` reads the slots from the interface). Calls from the library through `Self` or a
metatype reach a client's overrides (`tests/modules/packages/GalleryApp`, verified with Swift).

## Not done (errors, or documented in the book)

- Overriding a generic or `async` `class func` (not dyn-compatible slots), and overriding a
  `class` member in a hierarchy of generic classes: errors. Calling them works, statically.
- A type member declared in an extension of the class is an ordinary static member: `Self` in it
  is the extended class (the extension is lowered outside the class's metatype).
- A `required init` that is failable or throws has no slot: constructing through a metatype
  with it is the "must use a 'required' initializer" error.
- A call through a metatype needs the metatype's class known at the call:
  `types.map { $0.init() }` needs its closure parameter annotated.
- Metatypes of other types (`Int.Type`) and of hierarchies without metatypes are unchanged:
  printable unit values.
