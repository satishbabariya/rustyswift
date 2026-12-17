# Closure members on trait objects (#360)

**Problem.** In RustySwift, a closure parameter lowers to `impl FnMut(A) -> B`, and an
`@escaping` one to `impl FnMut(A) -> B + 'static`. A closure result lowers to
`impl FnMut() -> R`. These make a trait method generic, so the trait is not dyn-compatible.
Two things were affected:
- `any P` failed with a leaked E0038;
- a class hierarchy (whose dispatch trait `C__Class` is always a trait object) rejected such
  members up front.

**Where.** `lower/dyncompat.rs` is a pass over the lowered crate, at the end of `lower_file`.
It touches only the traits used as `dyn T` (and their supertraits). A program without such a
trait lowers exactly as before.

**How.** Each closure member `m` of such a trait `T` is split in three:

| | |
|---|---|
| `T::__dyn_m` | the erased method. It takes `&mut dyn FnMut(A) -> B` (non-escaping) or `Box<dyn FnMut(A) -> B + 'static>` (escaping), and returns `Box<dyn FnMut() -> R + '_>`. The result is `'static` when the closure captures nothing (`use<>`). A default body moves here: a protocol extension's, or a hierarchy's body or slot method. |
| `impl T for X` | its `m` becomes `__dyn_m`. The body is unchanged, because the erased types implement `FnMut`. A closure result is boxed: `Box::new((|| body)())`, so a `return` in the body still works. |
| `T__Ext::m` | the Swift-facing signature, on an extension trait with a blanket `impl<S: T + ?Sized>` that forwards to `__dyn_m`. |

**Why an extension trait.** The issue suggested two other forwarders: `where Self: Sized`
methods, plus inherent methods on `dyn T`. Those cannot be called from a trait's default bodies,
where `Self: ?Sized`. A default body calling `m` on `self` is common: a protocol extension's
`total()` calling `visit`, or a hierarchy's slot calling its body method. They also do not reach
`dyn Sub` through a supertrait. The blanket impl covers all of these:
- concrete receivers;
- generic `S: T`;
- `dyn T`;
- `dyn Sub` where `Sub: T`;
- `self` in a default body.

Paths `T::m` are renamed to `T__Ext::m`.

**Still errors.**
- A generic or `async` requirement on a protocol used as `any P` is a Swift-worded error at the
  `any P`: "a protocol with a generic requirement ('f') cannot be used as 'any P' yet". The `async`
  error already existed.
- A generic or `async` member of a class hierarchy stayed an error here.
  [346-generic-async-methods](346-generic-async-methods.md) implements it later.

**Across modules (#380).** Whether a library erased a protocol depends on whether its own code
uses `any P`, and a client cannot see that in the interface. So a library (`--crate-type lib`)
always erases its **public** protocols, used as `any P` or not. A protocol with a generic member
is left as it is, and that is no error unless the library uses `any P`. A client then erases its
impls of every imported public protocol:
- `extern_protocol_sigs` lowers the requirements' signatures from the interface;
- `T__Ext` comes with the library's glob import.

A library's `open class` traits are handled the same way, through `hier_extern` (#346, step 6).
`tests/modules/packages/Runners` and `RunnersApp` cover two protocols: one the library uses as
`any Runner`, and one it does not.
