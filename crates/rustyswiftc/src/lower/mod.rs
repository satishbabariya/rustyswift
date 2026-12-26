//! Lowering: rustyswift AST → `rustc_ast::Crate`.
//!
//! - `mod.rs`  – context, crate/item lowering
//! - `ty.rs`   – types and bounds
//! - `pat.rs`  – patterns
//! - `expr.rs` – expressions (calls, literals, closures, operators)
//! - `stmt.rs` – statements and control flow

mod access;
mod assoc_exist;
mod async_rec;
mod actor;
mod attr;
mod boxes;
mod class;
mod class_self;
mod copies;
pub use copies::with_borrowing_params;
mod default_fns;
mod describe;
mod dispatch;
mod dyncompat;
pub mod dyn_cast;
mod element_ref;
mod expr;
/// The call lowering's arity renames, which the standard library's declarations take too.
pub use expr::ARITY_RENAMES;
mod format;
pub(crate) mod globals;
mod hier;
pub use globals::type_source;
pub use class::walk_block;
pub use dyncompat::EXT_SUFFIX;
mod infer;
mod item;
mod key_path;
mod meta;
pub(crate) mod macros;
pub(crate) mod lifted;
mod overload;
mod pat;
mod rust_types;
pub mod region;
mod self_reqs;
mod exist_meta;
mod sendable;
mod stmt;
mod stream;
mod task;
mod task_local;
mod isolation;
mod ty;
pub(crate) mod tyenv;
mod writeback;

use crate::fx::{HashMap, HashSet};

use rustc_ast as r;
use rustc_session::Session;
use thin_vec::{ThinVec, thin_vec};
use rustyswift_syntax::Diagnostic;
use rustyswift_syntax::ast::*;

use crate::index::Index;
use crate::rb::Rb;

/// Something `break`/`continue` can target.
#[derive(Clone, Debug)]
pub struct Breakable {
    pub swift_label: Option<String>,
    pub rust_label: String,
    pub kind: BreakKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BreakKind {
    Switch,
    Loop,
    /// `repeat { } while c`: `continue` = break out of the inner body block
    Repeat { body_label: String },
    /// labeled `if`/`do`
    Block,
}

/// Per-function lowering state.
#[derive(Default)]
pub struct FnCtx {
    /// a comparator closure's parameters, `&T`s (`expr_with` copies one passed as a `T`)
    pub comparator_params: HashSet<String>,
    pub throws: bool,
    /// `throws(E)`: `E`
    pub throws_ty: Option<Type>,
    /// Swift return type (for Optional promotion of `return` values)
    pub ret: Option<Type>,
    pub breakables: Vec<Breakable>,
    /// lowering the body of a standard-library `for e in self` that iterates internally
    /// (`try_for_each`, #470): `return v` leaves the closure with `ControlFlow::Break(v)`
    pub break_returns: bool,
    /// innermost enclosing `do` blocks: (rust label, typed errors) – `try`/`throw` target them
    pub do_labels: Vec<(String, bool)>,
    /// >0 while lowering a `try` operand that contains calls known to throw
    pub known_try: u32,
    /// inside an `init`: stored fields (lowered to locals `__self_<f>`)
    pub init: Option<InitCtx>,
    /// `$0`… closure context: highest index seen
    pub dollar_max: Option<u32>,
    /// a closure with written parameters: a `$0` in it is an enclosing closure's
    pub named_params: bool,
    /// nested functions declared in this body: name → return type (`func kind(_:) -> Kind?`)
    pub local_fn_rets: HashMap<String, Type>,
    /// the parameter types of nested functions (their type parameters `_`), for their
    /// collection-literal arguments (`size([1, 2])` for a `Set<Int>` parameter)
    pub local_fn_params: HashMap<String, Vec<Type>>,
    /// nested `async` functions declared in this body (a call is awaited)
    pub local_async_fns: HashSet<String>,
    /// nested functions declared in this body: name → the outer values they use, each with
    /// its first use there (region isolation, `region.rs`)
    pub local_fn_caps: HashMap<String, Vec<(String, rustyswift_syntax::Span)>>,
    /// nested functions and local closures (`let f = { … }`) declared in this body that
    /// return nothing
    pub local_void_fns: HashSet<String>,
    /// nested functions a task in this body uses, lowered as closures that own what they
    /// capture: the task takes a clone (`copied_captures`)
    pub task_nested_fns: HashSet<String>,
    /// nested functions without type parameters of their own that took the enclosing ones
    /// they use (`outer_generics_used`): uses name them explicitly (`best::<C>`), as a
    /// parameter named only through an associated type (`C.Element`) cannot be inferred
    pub nested_outer_generics: HashMap<String, Vec<String>>,
    /// `inout`/`borrowing` parameters: uses are lowered as `(*name)`
    pub deref_names: HashSet<String>,
    /// loop variables over a borrowed collection: a `T` that is not `Copy` is bound as `&T`,
    /// so a comparison takes the operand through `CmpOperand` (`compare_operand`)
    pub ref_binds: HashSet<String>,
    /// locals holding a requirement's result of an opaque `some P` receiver
    /// (`let v = make().render(s)`): printed through `ts_describe_any` (`opaque_assoc_rooted`)
    pub opaque_assoc_locals: HashSet<String>,
    /// local `var`s an escaping closure shares (`boxes.rs`): name → Swift type; uses go
    /// through the box, `Rc<rustyswift_rt::Field<T>>`
    pub boxed_vars: HashMap<String, Option<Type>>,
    /// local closures (and nested functions) that share boxed variables: `Clone`, so a
    /// closure that uses one gets its own copy
    pub box_fns: HashSet<String>,
    /// locals initialized from a labeled tuple literal: `t.second` → `t.1`
    pub tuple_labels: HashMap<String, Vec<Option<String>>>,
    /// names bound in this function so far (params, lets, pattern bindings): they shadow
    /// members reached through Swift's implicit `self`
    pub locals: HashSet<String>,
    /// inside a `static func` (no instance `self`)
    pub is_static: bool,
    /// local type environment: known Swift types of locals and parameters (see `tyenv.rs`)
    pub vars: HashMap<String, Type>,
    /// statement-list scopes, innermost last, with the `defer` blocks registered so far
    pub defers: Vec<DeferScope>,
    /// inside an instance method with a `&self` / `&mut self` receiver (and closures in it):
    /// `self` as a value is `(*self)`
    pub self_ref: bool,
    /// inside a `mutating` method (`&mut self`)
    pub mutating_self: bool,
    /// the synthesized `main` of top-level code: an unhandled `try` ends the program
    pub top_level: bool,
    /// innermost `try!` (`None`) / `try?` (`Some(label)`) whose operand is more than one call
    /// (`try! f() == x`): each throwing call inside unwraps, or breaks out with `None`
    pub try_wrap: Vec<Option<String>>,
    /// function-typed parameters (`impl FnMut`): passed on by value, not wrapped
    pub fn_params: HashSet<String>,
    /// `@escaping` async function parameters held as a shared closure (`ts_shared_async_fn<N>`):
    /// a task body that calls one gets its own reference, made when the task starts
    pub shared_async_fns: HashSet<String>,
    /// every `@escaping` function parameter held as a shared closure (`ts_shared_fn<N>`): it
    /// can be copied (`copies.rs`)
    pub shared_fns: HashSet<String>,
    /// unannotated locals holding a Rust closure or a returned `impl FnMut` (`let f = makeAdder(2)`,
    /// `let g = { … }`): stored as a Swift closure value through `ts_shared_fn<N>`
    pub impl_fns: HashSet<String>,
    /// lowering the clauses of a `do` whose body throws untyped errors (`stmt.rs`, `catch_chain`)
    pub catch_untyped: bool,
    /// >0 inside any `try`/`try?`/`try!` operand: a `rethrows` call there is not unwrapped
    pub any_try: u32,
    /// `type_of` results for this function's expressions (see `tyenv::TyCache`)
    pub ty_cache: tyenv::TyCache,
    /// how `self` is reached when it is a class object, when not the method's `&self`
    /// (init phase 2, closures capturing `self`); see `class.rs`
    pub class_self: Option<ClassSelf>,
    /// inside a class `init`: (failable, throws), for `return` in phase 2
    pub class_init: Option<(bool, bool)>,
    /// inside the part function of a designated `init` of a class with subclasses (`hier.rs`):
    /// the class, whose `self` value is `__self_obj` upcast to it
    pub hier_part: Option<String>,
    /// names captured `[weak x]` / `[unowned x]` by the closures being lowered: reads go
    /// through `.get()`
    pub ref_captures: HashMap<String, RefOwnership>,
    /// inside a class `init`: parameters moved into a stored property (`self.name = name`) →
    /// the property; later reads of the parameter read the property
    pub init_moved: HashMap<String, String>,
    /// `borrowing` parameters (`&T`): a `switch` over one matches through the reference (#65)
    pub borrow_params: HashSet<String>,
    /// a closure literal's body: a function-typed result is a stored closure (`Rc<dyn Fn>`, the
    /// return type of a function type is never `impl`), so a returned closure literal is boxed (#142)
    pub boxed_ret: bool,
    /// a function declared to return a function type with more than one `return`: each
    /// returned value is a `Box<dyn FnMut>`, so different closures share one type (#218)
    pub box_fn_ret: bool,
    /// an `init` that delegates (`self.init(…)`, `self = v`) or belongs to an enum: `self` is
    /// this local, a whole value of `Self` (#133)
    pub init_value: Option<String>,
    /// a stored closure literal created inside another closure: values it captures from the
    /// enclosing closure are copied in when it is created, and copied again where it uses them
    /// (an `Rc<dyn Fn>` can run many times, so it cannot give its captures away, #163)
    pub clone_caps: HashSet<String>,
    /// an `async` function, or async top-level code (an executor runs it): async calls are
    /// allowed (`docs/DESIGN.md`, "Concurrency")
    pub is_async: bool,
    /// >0 while lowering the operand of `await`: each async call inside gets its `.await`
    pub await_depth: u32,
    /// the global actor this function or closure is isolated to (`isolation.rs`)
    pub isolation: isolation::Isolation,
    /// is this code isolated to the actor `self` is (an actor's method, a `Task { }` started in
    /// one, a closure it runs)? In threaded mode it then holds the actor's turn. `Some(false)`: a
    /// `nonisolated` method, a task body that does not inherit the isolation, a `@Sendable`
    /// closure. `None`: as its context (`actor.rs`, `actor_self_isolated`, `in_actor_turn`)
    pub actor_turn: Option<bool>,
    /// a `@Sendable` closure (Swift's isolation messages say "from a Sendable closure")
    pub sendable_closure: bool,
    /// `async let` names → whether the child throws: a use awaits the child's value
    pub async_lets: HashMap<String, bool>,
    /// recursive nested functions lifted to take their captures as parameters (`lifted.rs`)
    pub lifted_fns: HashMap<String, lifted::Lifted>,
    /// which declaration a local name is bound to: a number per `bind_var`, saved and restored
    /// with the scope (a lifted function's call checks that its captures are not shadowed)
    pub binding_gen: HashMap<String, u32>,
    pub gen_counter: u32,
    /// an `async` function or method: its node in the call graph of awaited calls
    /// (`async_rec.rs`)
    pub async_key: Option<async_rec::AsyncKey>,
    /// the function or method being lowered: (owner, mangled name), for its recursive calls
    pub fn_key: Option<(String, String)>,
}

/// How `self` is reached inside a class's code (`class.rs`).
#[derive(Clone, Debug, PartialEq)]
pub enum ClassSelf {
    /// a local holding the object: `self` (the `&self` storage) or an `Rc` (`__self_obj`, `__self`)
    Strong(String),
    /// `[weak self]`: a `WeakRef` local
    Weak(String),
    /// `[unowned self]`: an `Unowned` local
    Unowned(String),
}

/// The `==` of a class: the Rust path of its body function (`Point::ts_op_eq`, or `ts_op_eq`
/// for a global `func ==`) and whether each operand is `borrowing` (taken by reference).
#[derive(Clone, Debug)]
pub struct ClassEq {
    pub call: String,
    pub borrowed: [bool; 2],
}

/// A statement list (`{ … }`) being lowered: its `defer` blocks, and how many breakables and
/// `do` blocks enclosed it (so an exit knows which scopes it leaves).
#[derive(Clone, Default)]
pub struct DeferScope {
    pub blocks: Vec<Block>,
    pub breakables: usize,
    pub dos: usize,
}

#[derive(Clone)]
pub struct InitCtx {
    pub fields: Vec<String>,
    pub failable: bool,
    pub throws: bool,
}

pub struct Lcx<'a> {
    pub rb: Rb,
    pub sess: &'a Session,
    pub ix: &'a Index,
    pub diags: Vec<Diagnostic>,
    gensym: u32,
    pub fns: Vec<FnCtx>,
    /// the functions the next awaited call may call (`async_rec.rs`). Consumed by `awaited`.
    pub async_callees: Vec<async_rec::AsyncKey>,
    /// each awaited call of a known function: caller, callee and the call's span
    pub async_edges: Vec<(async_rec::AsyncKey, async_rec::AsyncKey, rustc_span::Span)>,
    /// name of the type whose members are being lowered (for `Self`, `.case`)
    pub self_types: Vec<String>,
    /// generic parameter names in scope (never treated as constructors)
    pub generic_names: Vec<HashSet<String>>,
    /// per function being lowered: its own generic parameter names (with the protocols they
    /// are constrained to), and the types rooted in
    /// them (`T`, `C.Item`) that are printed or interpolated in its body; each gets an
    /// implied `: ::rustyswift_rt::SwiftDescription` bound (#216)
    /// per call being lowered: arguments hoisted out of it because an `inout` argument of the
    /// same call borrows a variable they read (#213)
    pub arg_preludes: Vec<Vec<(String, Box<r::Expr>)>>,
    pub describe_needs: Vec<(HashMap<String, Vec<String>>, Vec<Type>)>,
    /// swift label waiting for the next loop/switch (from `label: for …`)
    pub pending_label: Option<String>,
    /// set right before lowering a value for an `impl Fn` slot (a parameter or a return
    /// value): a closure there is not boxed. Consumed by the next `expr_with`.
    pub unboxed_fn: bool,
    /// the property whose observers are being lowered: assigning it there is a plain store
    pub observing: Option<String>,
    /// lowering a stored property's generated protocol witness (`item.rs`)
    pub witness_member: bool,
    /// the type parameters a same-type extension being lowered fixes (`extension Pair where
    /// Second == First`): an initializer's field locals use them for the declared field types
    pub ext_subst: HashMap<String, rustyswift_syntax::ast::Type>,
    /// Guards produced by text literal patterns (`case "+"`), taken by the pattern's user.
    pub pat_guards: Vec<Box<rustc_ast::Expr>>,
    /// Nesting depth of `pat_refutable` (1 = a whole pattern).
    pub pat_depth: usize,
    /// Closure parameter types bound while `type_of` looks into a closure body (innermost
    /// last); `type_of` takes `&self`, so this is a `RefCell`.
    pub ty_overlay: std::cell::RefCell<Vec<HashMap<String, Type>>>,
    /// set right before lowering the closure argument of a standard-library method that passes
    /// one element (`map`, `filter`, …): a closure with several parameters takes the element
    /// apart as a tuple (`zip(a, b).map { $1 - $0 }`). Consumed by the next closure.
    pub closure_tuple_param: bool,
    /// set with `closure_tuple_param`: the types of the closure's parameters when the receiver
    /// is an Array of class references (`books.map { $0.title }`), so members of `$0` resolve as
    /// class properties. Consumed by the next closure.
    pub closure_param_hint: Vec<Option<Type>>,
    /// result types for closures whose bodies are literals, by body span: a `map` whose result
    /// the context types (`let cs: [Character] = xs.map { $0 ? "#" : "." }`, `String(xs.map { … })`)
    pub closure_ret_hints: HashMap<(u32, u32), Type>,
    /// set right before resolving a method call's arguments: the receiver's element type when
    /// the receiver's own type is not known (`zip(a, b).map(+)`). Consumed by `foreign_args`.
    pub method_recv_elem: Option<Type>,
    /// the protocols that a protocol extension's where-clause requires of the protocol's
    /// associated types (`extension Container where Item: Numeric`), while its members lower
    pub assoc_bounds: Vec<(String, Vec<String>)>,
    /// set while lowering a nested function that the rest of its block returns as a value
    /// (`func next() -> Int { n += 1; return n }; return next`): its closure owns its captures
    pub returned_nested_fn: Option<String>,
    /// the nested function being declared, when the rest of its block only calls it
    pub call_only_nested_fn: Option<String>,
    /// the lifted function whose rewritten call is being lowered (it is not rewritten again:
    /// one that captures only `self` has the same arguments, `lifted.rs`)
    pub lowering_lifted_call: Option<rustyswift_syntax::Span>,
    /// lowering a parameter's type (`ty.rs`: a nested `some P` is allowed)
    pub in_param_ty: bool,
    /// the protocols some class conforms to (directly or by inheritance), and those some class
    /// of a hierarchy conforms to: computed once (`class_conformed_protocols`)
    pub class_conformed: std::cell::OnceCell<(HashSet<String>, HashSet<String>)>,
    /// set right before lowering a closure argument of an `@escaping` parameter: the closure is
    /// `move`. Consumed by the next closure.
    pub closure_escaping: bool,
    /// with `closure_escaping`: the closure (a nested function a task uses) takes a copy of
    /// every local it uses that it does not share, so the enclosing code keeps its own.
    /// Consumed by the next closure.
    pub closure_copies_all: bool,
    /// set right before lowering a task body (`Task { … }`, `async let`): the closure is the
    /// body of an `async move` block. Consumed by the next closure.
    pub closure_async: bool,
    /// set with `closure_async`: the body throws (Swift infers it from a `try` in the body)
    pub closure_force_throws: bool,
    /// throwing closures passed to `map`, `filter`, … (`try xs.map { try f($0) }`): by the
    /// start of the closure's body, how its result is adapted (`expr.rs`, `try_closure_shape`)
    pub try_closures: HashMap<u32, &'static str>,
    /// set right before lowering a task group's body: an `async` closure that borrows what it
    /// captures (the group awaits it in place). Consumed by the next closure.
    pub closure_scoped_async: bool,
    /// the file's actors, and their members reachable without `await` (`actor.rs`)
    pub actors: HashSet<String>,
    pub actor_free: HashSet<(String, String)>,
    /// global actors and the declarations isolated to them (`isolation.rs`)
    pub isolations: isolation::Isolations,
    /// the isolation of the next closure lowered (`Task.detached`, `MainActor.run`)
    pub closure_isolation_hint: isolation::Isolation,
    /// threaded mode: the next closure's `FnCtx::actor_turn` (a task body's)
    pub closure_actor_turn: Option<bool>,
    /// threaded mode: the `Task { }` being lowered inherits the actor turn of its context
    pub task_inherits_turn: bool,
    /// threaded mode: the receivers already holding an actor's turn in the access being lowered
    /// (`actor.rs`, `with_actor_turn`)
    pub actor_turn_names: HashSet<String>,
    /// actor isolation errors already reported (by span)
    pub actor_reported: HashSet<(u32, u32)>,
    /// protocol → a requirement of it that is generic or returns `some` (not usable as `any P`, #360)
    pub generic_protocols: HashMap<String, String>,
    /// an `AsyncSequence`/`AsyncIteratorProtocol` constraint was lowered: the file imports
    /// `AsyncIteratorProtocol` so `it.next()` works on `S.AsyncIterator`
    pub async_sequence_bound: bool,
    /// Inside an `extension Collection` (#330): `self` is a generic `C: ::rustyswift_rt::Collection`.
    pub collection_self: bool,
    /// a member of the `extension Collection` being lowered names `Index` or `SubSequence`
    pub collection_assoc_used: bool,
    /// lowering the members of an `extension Sequence`: `self` is a `__S: ::rustyswift_rt::SequenceView` (#372)
    pub sequence_self: bool,
    /// lowering the standard library's (`stdlib/`) `extension Sequence`: `self` is a
    /// `__S: ::rustyswift_rt::SwiftElements<__K>`, a receiver of any kind (#470)
    pub core_sequence_self: bool,
    /// `__TsTwinProbe` is declared (#384)
    pub twin_probe_declared: bool,
    /// `self_types.len()` while the members of an extension of a type or protocol declared
    /// outside the program (`extension Array`, `extension Sequence`) are lowered (#347)
    pub foreign_ext_depth: Option<usize>,
    /// the extended type or protocol as written (`String`, `Collection`) while
    /// `foreign_ext_depth` is set
    pub foreign_ext_head: String,
    /// the text type an `extension String` was written for (`Substring`, `StringProtocol`,
    /// `String`; `crate::index::text_extension_owner`) while `foreign_ext_depth` is set
    pub foreign_ext_text: String,
    /// set with `closure_escaping`: spell the closure's parameter types out (they come from a
    /// generic callee's parameter, with its type parameters inferred from the call's context)
    pub closure_annotate: bool,
    /// the expected type of the free-function call whose arguments are being lowered: infers a
    /// generic callee's type parameters from its return type (`order: by { $0.age }`)
    pub generic_call_expected: Option<Type>,
    /// the generic bounds of the function whose arguments are being lowered (a class object
    /// passed for an `S: Sequence` is wrapped, #359)
    pub callee_bounds: Vec<(String, Vec<String>)>,
    /// the parameter types of that function (an `any P` is opened for a type parameter only
    /// when no other parameter mentions it, SE-0352)
    pub callee_param_types: Vec<Type>,
    /// `S.Element` of a function's `S: Sequence where S.Element == X` parameter: `X` (its
    /// parameter is a `::rustyswift_rt::SequenceOf<X>`, see `Lcx::sequence_of_params`)
    pub seq_elem_subst: Vec<(String, Type)>,
    /// the overload base (`init_ts…`) of the initializer the construction being lowered calls,
    /// chosen by its argument types (#326)
    pub init_pick: Option<String>,
    /// crate structs/enums that get a reflecting `SwiftDescription` impl (`describe.rs`)
    pub printable: HashSet<String>,
    /// free generic functions → their type parameters that are printed, directly or by
    /// passing a parameter on to another such function (#216)
    pub describe_params: HashMap<String, HashSet<String>>,
    /// while the inherent methods of a generic type are lowered: the type's own parameters (with
    /// their protocols); a method that prints one gets a `SwiftDescription` bound of its own,
    /// and so do the methods (by name) that `describe::describe_methods` finds calling it (#233)
    pub inherent_type_params: Option<(HashMap<String, Vec<String>>, HashMap<String, HashSet<String>>)>,
    /// the type parameters a generic type's `description` / `debugDescription` prints (#397):
    /// its generated `Display` and `SwiftDescription` impls get the same `SwiftDescription`
    /// bounds as the getter
    pub description_bounds: Vec<rustyswift_syntax::ast::Type>,
    /// lowering a generic class's `description`: a value of a type parameter prints through
    /// `ts_describe_any` (the `Class` impl that calls it cannot carry a bound)
    pub describe_any: bool,
    /// the protocol the next `display_impl` calls `description` through (`description_protocol`)
    pub display_via: Option<String>,
    /// `any A & B` existentials used: hidden composite trait name → the protocols
    pub any_compositions: std::collections::BTreeMap<String, Vec<rustyswift_syntax::ast::Type>>,
    /// the protocols (and compositions) the program casts to at run time (`dyn_cast.rs`)
    pub dyn_cast_targets: std::collections::BTreeMap<String, dyn_cast::DynCastTarget>,
    /// the crate's values carry their conformances (`SwiftConforms`, `__ts_conforms`): a
    /// library, or a program with dynamic casts or `Any` (`dyn_cast.rs`)
    pub conformance_glue: bool,
    /// `Any`s made from a value of a generic parameter type, which carry no conformances (warned
    /// about when the program casts to a protocol a generic type conforms to)
    pub generic_any_boxes: Vec<(rustyswift_syntax::Span, String)>,
    /// the conformances declared by an extension with a `where` clause (type, protocols)
    pub swift_conditional: HashMap<String, Vec<String>>,
    /// the protocols with associated types, and their existentials (`assoc_exist.rs`)
    pub pat_exist: HashMap<String, assoc_exist::PatExist>,
    /// The protocols whose `any P` is passed for a generic parameter (opened, SE-0352), with
    /// the first such argument: `impl P for Box<dyn P>` (`assoc_exist.rs`).
    pub opened_protos: Vec<(String, rustyswift_syntax::Span)>,
    /// the core's protocols this program sees like a library's (`stdlib_core::SHARED_PROTOCOLS`)
    pub core_shared_protocols: HashSet<String>,
    /// (library, name): a library's own declaration of a name the core's glob also exports
    pub core_hidden: Vec<(String, String)>,
    /// the expected type of the method call whose arguments are being lowered (types
    /// `reduce`'s initial value: `items.reduce(0) { … }` returning `Double`)
    pub call_expected: Option<Type>,
    /// set right before lowering a closure whose first parameter is `&mut` (`reduce(into:)`'s
    /// accumulator): its uses are lowered as `(*acc)`. Consumed by the next closure.
    pub closure_inout_first: bool,
    /// set right before lowering a comparator closure (`sorted { … }`, whose parameters rustc
    /// types `&T`). Consumed by the next closure.
    pub closure_comparator: bool,
    /// set right before lowering a closure whose function type returns `Void` though the
    /// lowering has no type for it (a standard-library `forEach`): a one-expression body's
    /// value is discarded (`xs.forEach { continuation.yield($0) }`). Consumed by the next closure.
    pub closure_void_ret: bool,
    /// the next closure's element parameter is lent (`&T`, uses lowered as `(*x)`): see
    /// `element_ref.rs`. Consumed by the next closure.
    pub closure_ref_param: Option<String>,
    /// the last `foreign_args` lent an element closure's parameter: the call uses the runtime
    /// method's borrowing form (`ts_filter_ref`). Read right after the arguments are lowered.
    pub ref_closure_call: bool,
    /// operator body functions emitted so far, per owner (`V::ts_op_mul`): an overload of the
    /// same operator with other operand types gets a numbered name (#144)
    pub op_fn_names: HashMap<String, usize>,
    /// classes with a `==` (`static func ==` in the class, or a global `func ==` on two of its
    /// values): the body function, called by the class's `PartialEq` impls (`class_eq_impls`)
    pub class_eqs: HashMap<String, ClassEq>,
    /// classes with a `<`, likewise: called by the class's `PartialOrd` impls
    pub class_lts: HashMap<String, ClassEq>,
    /// the crate-local operator traits used by operators on classes (`__TsOp_add`), by method
    /// name (`class_op_traits_items`)
    pub class_op_traits: std::collections::BTreeMap<String, crate::lower::item::OpKind>,
    /// every class lowered in this crate, in order: its name, the span of the name, and for a
    /// plain class its generics and storage type (a hierarchy class has neither)
    pub lowered_classes: Vec<(String, rustyswift_syntax::Span, Option<(r::Generics, Box<r::Ty>)>)>,
    /// classes declaring `func hash(into:)`
    pub class_hashers: HashSet<String>,
    /// the `Sendable` classes, lowered to `Arc<C>` (`sendable.rs`)
    pub sendable_classes: HashSet<String>,
    /// does the module's source mention `Sendable` (`sendable.rs`, `mentions_sendable`)
    pub mentions_sendable: Option<bool>,
    /// lowering the `self.m(…)` a `super.m(…)` was rewritten to (`hier.rs`, `super_member`)
    pub super_call: bool,
    /// lowering a type member of class `C` that has a metatype (`meta.rs`): `Self` is the
    /// metatype the member was called on, its parameter `__meta`
    pub meta_self: Option<String>,
    /// the type arguments written on the type of a static call or construction about to be
    /// resolved (`Box<Double>(value: 1)`, `Box<Double>.make(1)`), for its arguments' types (#391)
    pub static_owner_args: Option<Vec<Type>>,
    /// protocols an `as?` / `as!` / `is` casts from to a class (`object_cast_impls`, #392)
    pub object_cast_protos: HashSet<String>,
    /// the requirements returning `Self` of each protocol a class conforms to (`self_reqs.rs`)
    pub self_reqs: HashMap<String, Vec<self_reqs::SelfReq>>,
    /// the instance requirements taking or returning `Self` of each class-constrained protocol
    /// (`class_self.rs`)
    pub class_self_reqs: HashMap<String, Vec<class_self::ClassSelfReq>>,
    /// lowering the cast to the class inside `x as? Self` (`class_self_cast`)
    pub in_self_cast: bool,
    /// requirements returning `Self` called on an `any P`: protocol, method, optional result
    /// (`self_reqs.rs`, `existential_self_call`)
    pub any_self_calls: HashSet<(String, String, bool)>,
    /// labels of the optional chains being lowered (innermost last): `a?` breaks out of it
    /// (with whether the chain mutates: `a?.b = v`, `xs?.append(1)`)
    pub chain_labels: Vec<(String, bool)>,
    /// spans of the chains being lowered, so the chain's own top is not lowered as a chain again
    pub chain_tops: Vec<(u32, u32)>,
    /// class properties being modified in place (`obj.p.modify(N, |__p| …)`): the property's
    /// name span → the closure parameter that stands for it (see `class.rs`)
    pub class_subst: Vec<(rustyswift_syntax::Span, String)>,
    /// the classes of hierarchies lowered so far, in order; their trait impls are emitted at
    /// the end of the crate (`hier.rs`)
    pub hier: Vec<(String, hier::HierClass)>,
    /// the superclasses of those classes that imported libraries declare (`hier.rs`)
    pub hier_extern: Vec<(String, hier::HierClass)>,
    /// top-level `let`s lowered to functions `__g_name()` because functions use them (#68)
    pub globals: HashMap<String, Type>,
    /// recursion depth of `expr_with` / `type_of` (see `tyenv::DepthGuard`)
    pub depth_guard: tyenv::DepthGuard,
    /// set while `metatype_value_member` types its receiver
    pub no_metatype_values: std::cell::Cell<bool>,
    /// (struct, field) defaults being inlined into a memberwise construction (see
    /// `default_fns`): re-entering one is reported instead of expanding forever
    pub inlining_defaults: Vec<(String, String)>,
    /// (struct, field) defaults that may construct their own struct again; they are lowered to
    /// a function `__default_<field>()` instead of being inlined (#362, see `default_fns.rs`)
    pub out_of_line_defaults: Option<std::rc::Rc<HashSet<(String, String)>>>,
    /// protocol-extension members that shadow a member of a protocol they refine (#121), by
    /// that ancestor protocol: (refining protocol, member). They go into the ancestor's impl
    /// for each type conforming to the refining protocol.
    pub shadow_exts: HashMap<String, Vec<(String, Item)>>,
    /// each program protocol's requirements with no default in an extension of it: a standard
    /// type's conformance (`extension Array: Container {}`) forwards them to its own members
    pub proto_plain_reqs: HashMap<String, Vec<Item>>,
    /// (standard type, Rust member name) → the name of its forwarder in the conformance module of
    /// such a conformance, which call sites use (the protocol's method of the same name would be
    /// ambiguous with the runtime's)
    pub builtin_witness_alias: HashMap<(String, String), String>,
    /// `Debug` dump of the places outside the body where the pattern bindings being rebound may
    /// be read (`rebind_in`); `None`: unknown (#202)
    pub rebind_elsewhere: Option<String>,
    /// top-level variables that declarations use, lowered to fields of the thread-local
    /// `__tsG` (#220): a `var` or `let` "property" of the globals
    pub global_cells: HashMap<String, crate::index::ClassProp>,
    /// the byte range of `main.swift` in a module of several files (its globals are set by
    /// top-level code; the others are lazy)
    pub main_file: Option<(u32, u32)>,
    /// names written with a module qualifier (`Swift.min`), by span start: never a member of
    /// `self` (#265)
    pub qualified: crate::fx::HashSet<u32>,
    /// the module of each qualified name (`Metric.x`: `Metric`), by span start
    pub qualifier: HashMap<u32, String>,
    /// the imported libraries' public globals, by (library, name): `Metric.x` has the type of
    /// `Metric`'s `x` when two libraries have an `x`
    pub extern_cell_types: HashMap<(String, String), Type>,
    /// functions overloaded by parameter type, renamed by `crate::overloads` (#266)
    pub overloads: crate::overloads::Overloads,
    /// whether some overload set is by result type (`overload.rs`), computed once
    pub ret_overloads: std::cell::OnceCell<bool>,
    /// the last `match_subject` lowered its subject by value (not through a reference)
    pub last_subject_by_value: bool,
    /// bindings (by span start) of matches made through a reference by `match_subject_for`
    pub owned_binds: HashSet<u32>,
    /// the global cells declared with `let` (assigning them is an error)
    pub global_lets: HashSet<String>,
    /// the `let` globals of imported libraries, by library
    pub extern_lets: HashSet<(String, String)>,
    /// global cells of an imported library: the library's static (`__tsG_Lib`) (#241)
    pub cell_base: HashMap<String, String>,
    /// `static var`s: (type, name) → cell field (#241)
    pub static_cells: HashMap<(String, String), String>,
    /// `@TaskLocal static var`s: cell field → declared type (`task_local.rs`)
    pub task_locals: HashMap<String, Type>,
    /// this crate declares global cells (it needs `#![feature(thread_local)]`)
    pub own_cells: bool,
    /// a library's public global variables, as interface declarations (`public var x: [Int]`)
    pub public_globals: Vec<String>,
    /// the crate of each item of `extern_items` (`import Lib`)
    pub extern_crates: Vec<String>,
    /// the source files (by start position) whose core free functions are already pinned
    /// against an `import std.<module>` glob (`item.rs`, #427)
    pub(crate) std_pinned: HashSet<rustc_span::BytePos>,
    /// the crate is a library (`--crate-type lib`): its public protocols are always erased
    /// (`dyncompat.rs`, #380)
    pub library: bool,
    /// the program links the standard library's RustySwift part (`rustyswift_core`); false while
    /// compiling that library itself (`stdlib_core.rs`)
    pub with_core: bool,
    /// `--threads N`: the program runs on the threaded executor (`rustyswift_rt::task::mt`) with
    /// `N` workers (`0`: one per CPU)
    pub threads: Option<usize>,
    /// region isolation's checks (`region.rs`): off, warnings, or Swift 6's errors
    pub region_mode: region::RegionMode,
    /// the task spawns the lowering saw, for `check_regions`
    pub spawn_sites: Vec<region::SpawnSite>,
    /// the `withTaskGroup` bodies being lowered: the child type, when it is not Sendable and
    /// the group's own type does not say it (`sendable.rs`, `check_group_child`)
    pub group_children: Vec<Option<Type>>,
    /// the calls (by span) inside a `try` whose error is a class object (`Result<T, C>.get()`, a
    /// `throws(C)` function): `apply_try_inner` makes it a `ClassError` for an untyped catch
    pub class_error_calls: HashSet<(u32, u32)>,
    /// the closures of the tasks that do not run with the isolation of the code that starts
    /// them (`Task.detached { }`, `group.addTask { }`): code in them is nonisolated
    pub detached_closures: Vec<rustyswift_syntax::Span>,
    /// a task body being lowered: the depth of its function context, and the type of the
    /// first value it returns (for `region.rs`'s message)
    pub region_ret: Vec<(usize, Option<Type>)>,
    /// threaded mode: the expressions being lowered, checked once for a hop to the main thread
    pub hop_spans: HashSet<(u32, u32)>,
    /// the protocols each generic parameter in scope is constrained to, by
    /// (`generic_names` depth, name) (#198)
    pub generic_bounds: HashMap<(usize, String), Vec<String>>,
    /// the generic parameters (with bounds and `where` clauses) declared at each
    /// `generic_names` depth, for a lifted nested function (`lifted.rs`)
    pub generic_decls: HashMap<usize, Generics>,
    /// protocols whose existential (`any P`, `Box<dyn P>`) is `Clone` through the hidden
    /// `__TsClone_P` supertrait (#123, #201)
    pub clone_protos: HashSet<String>,
    /// protocols with static or initializer requirements whose `any P` exists: those members
    /// are `where Self: Sized` (`compute_clone_protocols`)
    pub existential_protos: HashSet<String>,
    /// per protocol of `existential_protos`: the members of `__TsMeta_P` (`exist_meta.rs`), for
    /// the implementation for a class hierarchy's metatype
    pub exist_meta_members: HashMap<String, Vec<exist_meta::MetaMember>>,
    /// the protocols with static requirements or initializers (an `any P` opened for a generic
    /// parameter remembers what they are called on, `ts_open_arg`)
    pub static_protos: HashSet<String>,
    /// per protocol that a class of a hierarchy conforms to: its static requirements (not
    /// initializers), as lowered in its trait (`hier.rs`, `hier_static_reqs`)
    pub proto_static_reqs: HashMap<String, Vec<Box<rustc_ast::Fn>>>,
    /// the `open` generic methods of the classes of this crate and its imports, by class and
    /// member key; the protocols whose `any P` can conform to `P`; and those of this crate that
    /// an `open` generic method here may erase a type parameter to, which get
    /// `impl P for Box<dyn P>` (`hier.rs`, `compute_open_generics`, #423)
    pub open_generics: HashMap<(String, String), Item>,
    pub erasable_protos: HashSet<String>,
    pub erased_protos: HashSet<String>,
    /// the items of imported rustyswift interfaces (indexed, not lowered)
    pub extern_items: Vec<Item>,
    /// `--implicit-copies` (`copies.rs`): moves followed by a use become copies
    pub implicit_copies: bool,
    /// with `implicit_copies`: every move the liveness analysis found, by span
    pub moves: HashMap<rustyswift_syntax::Span, crate::liveness::MoveSite>,
    /// with `implicit_copies`: per closure body, the captures a `move` closure copies
    pub capture_copies: HashMap<rustyswift_syntax::Span, Vec<String>>,
    /// `for` loops that borrow their sequence (`liveness::Analysis::borrowed_fors`)
    pub borrowed_fors: HashSet<rustyswift_syntax::Span>,
    /// with `implicit_copies`: per closure body, its captures that borrow from a parameter whose
    /// borrow is being inferred (`liveness::Analysis::capture_origins`)
    pub capture_origins: HashMap<rustyswift_syntax::Span, Vec<(String, rustyswift_syntax::Span)>>,
    /// parameters (name spans) declared `borrowing` by inference (C2, `copies.rs`)
    pub inferred_params: HashSet<rustyswift_syntax::Span>,
    /// in: arguments of Rust calls that rustc found must be borrowed (a `String` where a `&str`,
    /// `&String` or pattern is expected, any other value where a `&T` is): they lower to `&x`, a
    /// string literal to a `&str` (#427)
    pub borrow_args: HashSet<rustyswift_syntax::Span>,
    /// out: the arguments of Rust calls a borrow could fix, for the driver to match against
    /// rustc's errors (`borrow_args`)
    pub borrow_candidates: HashSet<rustyswift_syntax::Span>,
    /// in: lent temporaries (`csv.split("\(sep)")`) that rustc found are dropped while still
    /// borrowed (`E0716`, `let it = csv.split("\(sep)")` used later): each is stored in a hidden
    /// variable declared before the statement, so it lives as long as the statement's bindings
    /// (#427)
    pub hoist_args: HashSet<rustyswift_syntax::Span>,
    /// out: the arguments lent as temporaries, for the driver to match against rustc's
    /// `E0716` (`hoist_args`)
    pub lent_temps: HashSet<rustyswift_syntax::Span>,
    /// the hidden variables of `hoist_args` of the statement being lowered, declared before it
    /// (`None` outside a statement)
    pub stmt_temps: Option<Vec<String>>,
    /// the `implicit-copy` lint's level (`-W implicit-copy`, `-D implicit-copy`); `None`: allowed
    pub copy_lint: Option<rustyswift_syntax::diag::Level>,
    /// the lint's first report carries a note on where it comes from
    pub copy_lint_noted: bool,
    /// the `unneeded-copy` lint's level: an explicit `copy` that copies nothing the program needs
    pub unneeded_lint: Option<rustyswift_syntax::diag::Level>,
    pub unneeded_lint_noted: bool,
    /// `copy x` at `x`'s last use (`liveness::Analysis::last_copies`)
    pub last_copies: HashSet<rustyswift_syntax::Span>,
    /// `[x]` capture-list entries whose `x` is not used afterwards (`liveness::Analysis::last_captures`)
    pub last_captures: HashSet<rustyswift_syntax::Span>,
    /// `x.map { … }` at `x`'s last use (`liveness::Analysis::last_receivers`)
    pub last_receivers: HashSet<rustyswift_syntax::Span>,
    /// with `implicit_copies`: per closure body, the captures a `move` closure takes at their last
    /// use (`liveness::Analysis::capture_moves`)
    pub capture_moves: HashMap<rustyswift_syntax::Span, Vec<String>>,
    /// the program writes `weak` or `unowned` somewhere: a class object's lifetime can be
    /// observed (`copies.rs`, `lifetime_observable`)
    pub weak_refs_used: bool,
    /// the captures the closure being lowered gets copies of already (a task body's `copy x`
    /// and shared closures, `task.rs`; a stored closure's nested captures, `expr.rs`): the
    /// implicit copies leave them out (`copies.rs`, `capture_copy_stmts`)
    pub capture_precopied: Vec<String>,
    /// the `var` declarations (their names' spans) that are boxed (`boxes.rs`)
    pub box_decls: HashSet<rustyswift_syntax::Span>,
    /// the bodies (spans) of the closures and nested functions that share boxed variables and
    /// escape (`boxes.rs`): `move` closures
    pub box_escaping: HashSet<rustyswift_syntax::Span>,
    /// the closure lowered last shares boxed variables (`boxes.rs`)
    pub closure_shares_boxes: bool,
    /// lowering an `async let`'s child closure: its implicit copies (`liveness.rs`,
    /// `async_let_copies`) also leave out the captures it copies already, whatever their type
    pub async_let_closure: bool,
    /// with `implicit_copies`: the variables the call being lowered passes `inout`
    pub call_inout_roots: Vec<String>,
    /// `liveness::Analysis::for_origins`
    pub for_origins: HashMap<rustyswift_syntax::Span, rustyswift_syntax::Span>,
    /// out: the inferred parameters the lowering had to copy, which must be owned instead
    pub param_copies: HashSet<rustyswift_syntax::Span>,
    /// with `implicit_copies`: arguments being lowered for a `borrowing` parameter
    pub borrowed_args: HashSet<rustyswift_syntax::Span>,
    /// the expression `expr_with` copied last, so an enclosing lowering of the same expression
    /// does not copy it again
    pub copied: Option<rustyswift_syntax::Span>,
    /// the calls whose `Self` result has been downcast (`covariant_self_result`), innermost
    /// lowering last: an expression lowered again around its own lowering is not cast twice
    pub self_cast: Vec<rustyswift_syntax::Span>,
    /// with `implicit_copies`: the crate's `~Copyable` types, which are never copied implicitly
    pub noncopyable: HashSet<String>,
    /// Swift's `private` members and where each is visible (`access.rs`)
    pub access: access::Access,
}

impl<'a> Lcx<'a> {
    pub fn new(rb: Rb, sess: &'a Session, ix: &'a Index) -> Self {
        Lcx {
            rb,
            sess,
            ix,
            diags: vec![],
            gensym: 0,
            fns: vec![FnCtx::default()],
            async_callees: vec![],
            async_edges: vec![],
            self_types: vec![],
            generic_names: vec![],
            describe_needs: vec![],
            arg_preludes: vec![],
            pending_label: None,
            unboxed_fn: false,
            observing: None,
            witness_member: false,
            ext_subst: HashMap::default(),
            pat_guards: Vec::new(),
            pat_depth: 0,
            ty_overlay: Default::default(),
            closure_tuple_param: false,
            closure_param_hint: Vec::new(),
            closure_ret_hints: HashMap::default(),
            method_recv_elem: None,
            assoc_bounds: Vec::new(),
            returned_nested_fn: None,
            call_only_nested_fn: None,
            lowering_lifted_call: None,
            in_param_ty: false,
            class_conformed: std::cell::OnceCell::new(),
            closure_escaping: false,
            closure_copies_all: false,
            closure_async: false,
            closure_force_throws: false,
            try_closures: HashMap::default(),
            closure_scoped_async: false,
            actors: HashSet::default(),
            actor_free: HashSet::default(),
            isolations: Default::default(),
            closure_isolation_hint: Default::default(),
            closure_actor_turn: None,
            task_inherits_turn: false,
            actor_turn_names: HashSet::default(),
            actor_reported: HashSet::default(),
            generic_protocols: HashMap::default(),
            async_sequence_bound: false,
            collection_self: false,
            collection_assoc_used: false,
            sequence_self: false,
            core_sequence_self: false,
            twin_probe_declared: false,
            foreign_ext_depth: None,
            foreign_ext_head: String::new(),
            foreign_ext_text: String::new(),
            closure_annotate: false,
            generic_call_expected: None,
            callee_bounds: Vec::new(),
            callee_param_types: Vec::new(),
            seq_elem_subst: Vec::new(),
            init_pick: None,
            printable: HashSet::default(),
            describe_params: HashMap::default(),
            inherent_type_params: None,
            description_bounds: Vec::new(),
            describe_any: false,
            display_via: None,
            any_compositions: Default::default(),
            dyn_cast_targets: Default::default(),
            conformance_glue: false,
            generic_any_boxes: vec![],
            swift_conditional: HashMap::default(),
            pat_exist: HashMap::default(),
            opened_protos: vec![],
            core_shared_protocols: HashSet::default(),
            core_hidden: Vec::new(),
            call_expected: None,
            closure_inout_first: false,
            closure_comparator: false,
            closure_void_ret: false,
            closure_ref_param: None,
            ref_closure_call: false,
            op_fn_names: HashMap::default(),
            class_eqs: HashMap::default(),
            class_lts: HashMap::default(),
            class_op_traits: Default::default(),
            lowered_classes: vec![],
            class_hashers: HashSet::default(),
            sendable_classes: sendable::sendable_classes(ix),
            mentions_sendable: None,
            super_call: false,
            meta_self: None,
            static_owner_args: None,
            object_cast_protos: HashSet::default(),
            self_reqs: HashMap::default(),
            class_self_reqs: HashMap::default(),
            in_self_cast: false,
            any_self_calls: HashSet::default(),
            chain_labels: vec![],
            chain_tops: vec![],
            class_subst: Vec::new(),
            hier: Vec::new(),
            hier_extern: Vec::new(),
            globals: HashMap::default(),
            depth_guard: Default::default(),
            no_metatype_values: Default::default(),
            inlining_defaults: Vec::new(),
            out_of_line_defaults: None,
            shadow_exts: HashMap::default(),
            proto_plain_reqs: HashMap::default(),
            builtin_witness_alias: HashMap::default(),
            rebind_elsewhere: None,
            global_cells: HashMap::default(),
            main_file: None,
            qualified: Default::default(),
            qualifier: Default::default(),
            extern_cell_types: Default::default(),
            last_subject_by_value: false,
            owned_binds: HashSet::default(),
            overloads: Default::default(),
            ret_overloads: Default::default(),
            global_lets: HashSet::default(),
            extern_lets: HashSet::default(),
            generic_decls: HashMap::default(),
            cell_base: HashMap::default(),
            static_cells: HashMap::default(),
            task_locals: HashMap::default(),
            own_cells: false,
            public_globals: Vec::new(),
            extern_crates: Vec::new(),
            std_pinned: HashSet::default(),
            library: false,
            with_core: false,
            threads: None,
            region_mode: Default::default(),
            spawn_sites: vec![],
            group_children: Vec::new(),
            class_error_calls: HashSet::default(),
            detached_closures: vec![],
            region_ret: vec![],
            hop_spans: Default::default(),
            implicit_copies: false,
            moves: HashMap::default(),
            capture_copies: HashMap::default(),
            borrowed_fors: HashSet::default(),
            capture_origins: HashMap::default(),
            inferred_params: HashSet::default(),
            borrow_args: HashSet::default(),
            borrow_candidates: HashSet::default(),
            hoist_args: HashSet::default(),
            lent_temps: HashSet::default(),
            stmt_temps: None,
            copy_lint: None,
            copy_lint_noted: false,
            unneeded_lint: None,
            unneeded_lint_noted: false,
            last_copies: HashSet::default(),
            last_captures: HashSet::default(),
            last_receivers: HashSet::default(),
            capture_moves: HashMap::default(),
            weak_refs_used: false,
            capture_precopied: Vec::new(),
            box_decls: HashSet::default(),
            box_escaping: HashSet::default(),
            closure_shares_boxes: false,
            async_let_closure: false,
            call_inout_roots: Vec::new(),
            for_origins: HashMap::default(),
            param_copies: HashSet::default(),
            borrowed_args: HashSet::default(),
            copied: None,
            self_cast: Vec::new(),
            noncopyable: HashSet::default(),
            access: access::Access::default(),
            generic_bounds: HashMap::default(),
            clone_protos: HashSet::default(),
            existential_protos: HashSet::default(),
            exist_meta_members: HashMap::default(),
            static_protos: HashSet::default(),
            proto_static_reqs: HashMap::default(),
            open_generics: HashMap::default(),
            erased_protos: HashSet::default(),
            erasable_protos: HashSet::default(),
            extern_items: Vec::new(),
        }
    }

    pub fn sp(&self, s: rustyswift_syntax::Span) -> rustc_span::Span {
        self.rb.sp(s)
    }
    pub fn ident(&self, id: &Ident) -> rustc_span::Ident {
        self.rb.ident(&id.name, self.sp(id.span))
    }
    pub fn err(&mut self, span: rustyswift_syntax::Span, msg: impl Into<String>) {
        self.diags.push(Diagnostic::error(span, msg));
    }
    pub fn err_with_note(&mut self, span: rustyswift_syntax::Span, msg: impl Into<String>, note: impl Into<String>) {
        self.diags.push(Diagnostic::error(span, msg).with_note(note));
    }
    pub fn gensym(&mut self, base: &str) -> String {
        self.gensym += 1;
        format!("__{base}{}", self.gensym)
    }
    pub fn fcx(&mut self) -> &mut FnCtx {
        self.fns.last_mut().expect("function context")
    }
    pub fn self_type_name(&self) -> Option<String> {
        self.self_types.last().cloned()
    }
    /// Enter a scope declaring generic parameters (names only).
    pub fn push_generic_names(&mut self, names: HashSet<String>) {
        self.generic_names.push(names);
        let d = self.generic_names.len();
        self.generic_bounds.retain(|(depth, _), _| *depth < d);
        self.generic_decls.retain(|depth, _| *depth < d);
    }

    /// Enter a scope declaring these generic parameters, remembering their protocol bounds.
    pub fn push_generics(&mut self, g: &Generics) {
        self.push_generic_names(g.params.iter().map(|p| p.name.name.clone()).collect());
        let d = self.generic_names.len();
        self.generic_decls.insert(d, g.clone());
        for p in &g.params {
            let ps: Vec<String> = p.bounds.iter().flat_map(bound_names).collect();
            self.generic_bounds.entry((d, p.name.name.clone())).or_default().extend(ps);
        }
        for req in &g.where_clause {
            if let Requirement::Conforms(t, ps) = req
                && let TypeKind::Path(segs) = &t.kind
                && (1..=2).contains(&segs.len())
                && segs.iter().all(|s| s.generic_args.is_empty())
            {
                // `where T: P`, and `where T.Magnitude: P` under the key `T.Magnitude`
                let key = segs.iter().map(|s| s.name.name.as_str()).collect::<Vec<_>>().join(".");
                let names: Vec<String> = ps.iter().flat_map(bound_names).collect();
                self.generic_bounds.entry((d, key)).or_default().extend(names);
            }
        }
    }

    /// The protocols the generic parameter `n` in scope is constrained to (directly).
    pub fn generic_protocols(&self, n: &str) -> Vec<String> {
        for d in (1..=self.generic_names.len()).rev() {
            if self.generic_names[d - 1].contains(n) {
                return self.generic_bounds.get(&(d, n.to_string())).cloned().unwrap_or_default();
            }
        }
        vec![]
    }

    /// The index that declares protocol `p`: the program's (with the imported libraries'), else
    /// the core's (`Strideable`), whose requirements a program's conforming type then witnesses.
    pub fn protocol_index(&self, p: &str) -> Option<&'a crate::index::Index> {
        if self.ix.protocols.contains_key(p) {
            return Some(self.ix);
        }
        self.ix.core.as_deref().filter(|c| c.protocols.contains_key(p))
    }

    /// The declaration of protocol `p`, the program's or the core's (`protocol_index`).
    pub fn protocol_info(&self, p: &str) -> Option<&'a crate::index::ProtocolInfo> {
        self.protocol_index(p)?.protocols.get(p)
    }

    /// Whether `a` is an associated type of a protocol the generic parameter `t` in scope is
    /// constrained to (`T.Stride` for `T: Strideable`), the program's or the core's.
    pub fn is_generic_assoc(&self, t: &str, a: &str) -> bool {
        self.is_generic_name(t)
            && self.generic_protocols(t).iter().any(|p| {
                self.protocol_index(p).is_some_and(|ix| ix.owners_for(p).iter().any(|o| ix.protocols.get(o).is_some_and(|i| i.assoc_types.contains(a))))
            })
    }

    /// Whether `p` is a protocol of the core's that refines `q` (`Strideable` refines `Comparable`).
    pub fn core_protocol_refines(&self, p: &str, q: &str) -> bool {
        !self.ix.protocols.contains_key(p) && self.ix.core.as_deref().is_some_and(|c| c.protocols.contains_key(p) && c.owners_for(p).iter().any(|o| o == q))
    }

    /// The protocols a function's where-clause constrains `T.A` to (`where T.Magnitude: P`),
    /// for the generic parameter `t` in scope.
    pub fn generic_assoc_protocols(&self, t: &str, a: &str) -> Vec<String> {
        for d in (1..=self.generic_names.len()).rev() {
            if self.generic_names[d - 1].contains(t) {
                return self.generic_bounds.get(&(d, format!("{t}.{a}"))).cloned().unwrap_or_default();
            }
        }
        vec![]
    }

    pub fn is_generic_name(&self, n: &str) -> bool {
        self.generic_names.iter().any(|s| s.contains(n))
    }

    /// Lower a whole file to a crate.
    pub fn lower_file(&mut self, file: &File, whole: rustc_span::Span) -> r::Crate {
        let sp = whole;
        let mut items: ThinVec<Box<r::Item>> = ThinVec::new();
        // `use ::rustyswift_rt::prelude::*;`
        // unused in programs that need nothing from the runtime; that warning would point at line 1
        let mut prelude = self.rb.use_glob(&["rustyswift_rt", "prelude"], sp.shrink_to_lo());
        prelude.attrs.push(self.rb.attr_list(self.sess, "allow", &["unused_imports"], false, sp.shrink_to_lo()));
        items.push(prelude);
        // `use ::rustyswift_core::*;`: the standard library's RustySwift part (`stdlib/`)
        if self.with_core {
            let mut core = self.rb.use_glob(&["rustyswift_core"], sp.shrink_to_lo());
            core.attrs.push(self.rb.attr_list(self.sess, "allow", &["unused_imports"], false, sp.shrink_to_lo()));
            items.push(core);
            for (krate, n) in self.core_hidden.clone() {
                let lo = sp.shrink_to_lo();
                let mut u = self.rb.use_simple(self.rb.global_path(&[&krate, &n], lo), lo);
                u.attrs.push(self.rb.attr_list(self.sess, "allow", &["unused_imports"], false, lo));
                items.push(u);
            }
        }
        self.async_sequence_bound = false;
        self.access.collect(&file.items, &self.overloads);

        if self.implicit_copies {
            self.collect_moves(file);
        }
        (self.actors, self.actor_free) = actor::collect(file);
        self.isolations = isolation::collect(file, &self.extern_items, &self.ix.types);
        self.check_global_actor_decls(file);
        self.check_global_concurrency_safety(file);
        self.check_nonisolated_vars(file);
        self.generic_protocols = file
            .items
            .iter()
            .filter_map(|it| match &it.kind {
                ItemKind::Protocol(p) => p
                    .members
                    .iter()
                    .find_map(|m| match &m.kind {
                        ItemKind::Func(f) if !f.generics.params.is_empty() || f.ret.as_ref().is_some_and(|t| matches!(t.kind, TypeKind::Some(_))) => Some(f.name.name.clone()),
                        _ => None,
                    })
                    .map(|m| (p.name.name.clone(), m)),
                _ => None,
            })
            .collect();
        self.compute_printable(file);
        self.compute_describe_params(file);
        self.compute_clone_protocols(file);
        self.compute_conformance_glue(file);
        self.compute_pat_existentials(file);
        self.compute_open_generics(file);
        self.extern_class_self_reqs();
        let mut top_owned: Vec<Stmt> = vec![];
        let mut has_main_fn = false;
        for item in &file.items {
            match &item.kind {
                ItemKind::Stmt(s) => top_owned.push(s.clone()),
                ItemKind::Var(_) => top_owned.push(Stmt { kind: StmtKind::Item(Box::new(item.clone())), span: item.span }),
                ItemKind::Func(f) if f.name.name == "main" && f.params.is_empty() => {
                    has_main_fn = true;
                }
                _ => {}
            }
        }
        // Top-level `let`/`var` become locals of the synthesized `main`.
        // (Swift's main.swift globals; v0 does not support referencing them from functions.)
        let top_stmts: Vec<&Stmt> = top_owned.iter().collect();
        let mut globals = self.top_level_globals(file);
        items.append(&mut globals);
        let mut items_out = self.lower_items(file.items.iter().filter(|i| !matches!(i.kind, ItemKind::Stmt(_) | ItemKind::Var(_))).collect());
        items.append(&mut items_out);
        if !self.hier.is_empty() {
            items.extend(self.hier_impls(sp));
        }
        items.extend(self.class_eq_impls());
        if self.async_sequence_bound {
            // a method of a bound on an associated type (`S.AsyncIterator`) needs its trait in
            // scope. Only this trait: `AsyncSequence.makeAsyncIterator(self)` in scope would be
            // picked over a type's own `&self` method and consume the sequence.
            let lo = sp.shrink_to_lo();
            let path = self.rb.global_path(&["rustyswift_rt", "AsyncIteratorProtocol"], lo);
            let mut u = self.rb.item(
                r::ItemKind::Use(r::UseTree { prefix: path, kind: r::UseTreeKind::Simple(Some(self.rb.ident("_", lo))) }),
                r::AttrVec::new(),
                false,
                lo,
            );
            u.attrs.push(self.rb.attr_list(self.sess, "allow", &["unused_imports"], false, lo));
            items.insert(1, u);
        }

        let at_main = self.at_main_entry(file, !top_stmts.is_empty() || has_main_fn);
        let has_at_main = at_main.is_some();
        if let Some(item) = at_main {
            items.push(item);
        }
        if !top_stmts.is_empty() && !has_at_main {
            if has_main_fn {
                self.err(top_stmts[0].span, "top-level statements cannot be combined with a `func main()`");
            }
            let first = top_stmts[0].span;
            let last = top_stmts[top_stmts.len() - 1].span;
            let body_sp = self.sp(first.to(last));
            // top-level code that awaits runs on the executor (`docs/DESIGN.md`, "Concurrency")
            // (or that starts tasks anywhere: a task needs the executor even from synchronous code)
            let is_async = top_owned.iter().any(|s| task::starts_tasks(s) || !class::walk_stmt(s, &mut |e| !matches!(e.kind, ExprKind::Await(_))))
                || task::file_starts_tasks(file);
            // top-level code that awaits is on the main actor (SE-0343), other top-level code
            // is nonisolated
            let isolation = if isolation::top_level_awaits(file) { isolation::Isolation::Actor("MainActor".into()) } else { isolation::Isolation::Nonisolated };
            self.fns.push(FnCtx { top_level: true, is_async, isolation, ..FnCtx::default() });
            let mut stmts = ThinVec::new();
            self.stmts_into(&top_owned, &mut stmts);
            self.fns.pop();
            let body = self.rb.block(stmts, body_sp);
            let body = if is_async {
                let fut = self.rb.async_block(body, true, body_sp);
                let run = self.block_on(fut, body_sp);
                self.rb.block(thin_vec![self.rb.semi(run)], body_sp)
            } else {
                body
            };
            let name = self.rb.ident("main", body_sp.shrink_to_lo());
            let generics = self.rb.generics(ThinVec::new(), ThinVec::new(), body_sp.shrink_to_lo());
            let f = self.rb.fn_(name, generics, ThinVec::new(), None, Some(body), false, body_sp);
            items.push(self.rb.item(r::ItemKind::Fn(f), r::AttrVec::new(), false, body_sp));
        }

        // A file with only declarations still builds as a program: synthesize an empty `main`
        // (unless rustc was asked for library crate types only, e.g. `--crate-type lib`).
        let types = &self.sess.opts.crate_types;
        let wants_bin = types.is_empty() || types.iter().any(|t| format!("{t:?}") == "Executable");
        if top_stmts.is_empty() && !has_main_fn && !has_at_main && wants_bin {
            let msp = sp.shrink_to_hi();
            let body = self.rb.block(ThinVec::new(), msp);
            let name = self.rb.ident("main", msp);
            let generics = self.rb.generics(ThinVec::new(), ThinVec::new(), msp);
            let f = self.rb.fn_(name, generics, ThinVec::new(), None, Some(body), false, msp);
            items.push(self.rb.item(r::ItemKind::Fn(f), r::AttrVec::new(), false, msp));
        }

        // the conformance tables of dynamic casts to protocols (after every body is lowered)
        // each struct's and enum's conformances, for dynamic casts (`dyn_cast.rs`)
        let conditional = self.conformance_items(&mut items, sp);
        items.extend(self.dyn_cast_items(&conditional, sp));
        items.extend(self.any_composition_items(sp));
        // after every body is lowered: casts in the top-level code record protocols too
        self.object_cast_impls(&mut items, sp);
        // the class side of requirements returning `Self`, on every class's impls
        self.self_req_impls(&mut items);
        self.class_self_impls(&mut items);
        items.extend(self.class_op_trait_items(sp));
        // closure members of traits used as trait objects (#360)
        self.erase_closure_members(&mut items);
        // the existentials of protocols with associated types (after the traits are complete)
        self.pat_existential_items(&mut items, sp);
        self.opened_existential_impls(&mut items, sp);
        // after every body is lowered: box the awaited calls of recursive async functions
        self.box_recursive_awaits(&mut items);
        // region isolation: what each task's closure sends (`region.rs`)
        self.check_regions(file);
        let attrs = self.crate_attrs(sp);
        r::Crate {
            id: r::DUMMY_NODE_ID,
            attrs,
            items,
            spans: r::ModSpans { inner_span: whole, inject_use_span: whole.shrink_to_lo() },
            is_placeholder: false,
        }
    }

    /// `trait __TsAny_Scalable_Shape: Scalable + Shape` for each `any Scalable & Shape`, with
    /// every conforming type implementing it, and `Clone` for its box (each value clones itself).
    fn any_composition_items(&mut self, sp: rustc_span::Span) -> Vec<Box<r::Item>> {
        let mut out = vec![];
        for (name, ps) in std::mem::take(&mut self.any_compositions) {
            let bounds: ThinVec<r::GenericBound> = self
                .bounds(&ps)
                .into_iter()
                .filter(|b| !matches!(b, r::GenericBound::Trait(t) if t.trait_ref.path.segments.last().is_some_and(|s| matches!(s.ident.name.as_str(), "Send" | "Sync" | "SwiftSendable"))))
                .collect();
            // (the value's conformances, through one of the protocols: `dyn_cast.rs`)
            let conforms = match ty::composed_protocols(&ps).into_iter().find(|p| self.proto_has_conforms(p)) {
                Some(p) => format!("#[doc(hidden)] #[allow(dead_code)] pub fn __ts_dyn_conforms(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> {{ <Self as {p}>::__ts_conforms(self, __p) }}"),
                None => String::new(),
            };
            let src = format!(
                "#[doc(hidden)] #[allow(non_camel_case_types, private_bounds)] pub trait {name} {{ fn __ts_clone_any(&self) -> ::std::boxed::Box<dyn {name}>; fn __ts_as_any(&self) -> &dyn ::std::any::Any; }}\n\
                 impl<__T: ::std::clone::Clone + 'static> {name} for __T {{ fn __ts_clone_any(&self) -> ::std::boxed::Box<dyn {name}> {{ ::std::boxed::Box::new(::std::clone::Clone::clone(self)) }} fn __ts_as_any(&self) -> &dyn ::std::any::Any {{ self }} }}\n\
                 impl ::std::clone::Clone for ::std::boxed::Box<dyn {name}> {{ fn clone(&self) -> Self {{ (**self).__ts_clone_any() }} }}\n\
                 impl dyn {name} {{ #[doc(hidden)] #[allow(dead_code)] pub fn __ts_dyn_any(&self) -> &dyn ::std::any::Any {{ self.__ts_as_any() }} {conforms} }}"
            );
            let mut parsed = crate::tokens::parse_items(&self.sess.psess, &src, sp);
            for it in parsed.iter_mut() {
                match &mut it.kind {
                    r::ItemKind::Trait(t) => t.bounds.extend(bounds.iter().cloned()),
                    r::ItemKind::Impl(imp) if imp.of_trait.as_ref().is_some_and(|t| t.trait_ref.path.segments.last().is_some_and(|s| s.ident.name.as_str() == name)) => {
                        if let Some(p) = imp.generics.params.first_mut() {
                            p.bounds.extend(bounds.iter().cloned());
                        }
                    }
                    _ => {}
                }
            }
            out.extend(parsed);
        }
        out
    }

    /// `block_on(fut)`, or with `--threads N`, `block_on_threads(N, fut)`
    fn block_on(&mut self, fut: Box<r::Expr>, sp: rustc_span::Span) -> Box<r::Expr> {
        match self.threads {
            None => self.rb.call_global(&["rustyswift_rt", "task", "block_on"], thin_vec![fut], sp),
            Some(n) => {
                let n = self.rb.int(&n.to_string(), Some("usize"), sp);
                self.rb.call_global(&["rustyswift_rt", "task", "block_on_threads"], thin_vec![n, fut], sp)
            }
        }
    }

    /// `@main struct App { static func main() [async] [throws] }`: the program's `fn main`
    /// calls `App::main()`, on the executor when it is `async`, ending the program on an
    /// error when it `throws`.
    fn at_main_entry(&mut self, file: &File, has_top_code: bool) -> Option<Box<r::Item>> {
        let (item, name) = file.items.iter().find_map(|it| {
            if !it.attrs.iter().any(|a| a.path.len() == 1 && a.name.name == "main") {
                return None;
            }
            match &it.kind {
                ItemKind::Struct(d) | ItemKind::Class(d) => Some((it, d.name.clone())),
                ItemKind::Enum(d) => Some((it, d.name.clone())),
                _ => None,
            }
        })?;
        let sp = self.sp(item.span);
        if has_top_code {
            self.err(name.span, "'main' attribute cannot be used in a module that contains top-level code");
            return None;
        }
        let Some(f) = self.method_on(&name.name, "main", &[]).filter(|f| f.is_static) else {
            self.err(
                name.span,
                format!("'{}' is annotated with @main and must provide a main static function of type `() -> Void` or `() throws -> Void`", name.name),
            );
            return None;
        };
        let callee = self.rb.expr_path(self.rb.path(&[&name.name, expr::rename_method(&f.mangled)], sp));
        let mut call = self.rb.call(callee, ThinVec::new(), sp);
        if f.is_async {
            call = self.block_on(call, sp);
        }
        if f.throws {
            call = self.rb.call_global(&["rustyswift_rt", "ts_try_top"], thin_vec![call], sp);
        }
        let body = self.rb.block(thin_vec![self.rb.semi(call)], sp);
        let fname = self.rb.ident("main", sp);
        let generics = self.rb.generics(ThinVec::new(), ThinVec::new(), sp);
        let f = self.rb.fn_(fname, generics, ThinVec::new(), None, Some(body), false, sp);
        Some(self.rb.item(r::ItemKind::Fn(f), r::AttrVec::new(), false, sp))
    }

    fn crate_attrs(&mut self, sp: rustc_span::Span) -> r::AttrVec {
        let sp = sp.shrink_to_lo();
        let mut v = r::AttrVec::new();
        v.push(self.rb.attr_list(
            self.sess,
            "allow",
            &[
                "non_snake_case",
                "non_camel_case_types",
                "non_upper_case_globals",
                "dead_code",
                "unused_parens",
                "type_alias_bounds",
                "unused_mut",
                "unused_assignments",
                "unused_labels",
                "non_contiguous_range_endpoints",
                "unreachable_code",
                "unused_braces",
                "redundant_semicolons",
                // (a binding named like an enum case is a binding: `{ s in … }` beside `case s`)
                "bindings_with_variant_name",
                "clippy::all",
            ],
            true,
            sp,
        ));
        // matching inside `indirect` payloads (`Box<T>`) uses deref patterns (#139)
        v.push(self.rb.attr_list(self.sess, "feature", &["deref_patterns"], true, sp));
        // the globals that functions use live in a thread-local static (#220); in threaded mode,
        // in a plain one, with only the task-local bindings thread-local
        if self.own_cells && (self.threads.is_none() || !self.task_locals.is_empty()) {
            v.push(self.rb.attr_list(self.sess, "feature", &["thread_local"], true, sp));
        }
        v.push(self.rb.attr_list(self.sess, "allow", &["incomplete_features"], true, sp));
        // the standard library's RustySwift part: `_isDebugAssertConfiguration()` in its `assert`
        // is evaluated in the program that inlines it (rustyswift_rt::functions), and Rust's
        // compiler intrinsics are its `Builtin` (`std.intrinsics.ctpop(self)`, as Swift's
        // standard library calls `Builtin.int_ctpop`)
        if !self.with_core {
            v.push(self.rb.attr_list(self.sess, "feature", &["rustc_attrs", "core_intrinsics"], true, sp));
            v.push(self.rb.attr_list(self.sess, "allow", &["internal_features"], true, sp));
            v.push(self.rb.attr_word(self.sess, "rustc_preserve_ub_checks", true, sp));
        }
        v
    }
}

/// The protocol names in a constraint (`P`, `P & Q`).
fn bound_names(t: &Type) -> Vec<String> {
    match &t.kind {
        TypeKind::Composition(ps) => ps.iter().flat_map(bound_names).collect(),
        _ => crate::index::type_head_name(t).into_iter().collect(),
    }
}

/// Swift's collection protocols, which lower to the runtime's traits of the same names (#330).
/// Swift's numeric protocols, which the runtime declares as traits implemented by the primitive
/// numbers (`rustyswift_rt::numeric_protocols`), and `Strideable`, which only the core declares.
pub fn is_numeric_protocol(p: &str) -> bool {
    matches!(
        p,
        "AdditiveArithmetic" | "Numeric" | "Strideable" | "SignedNumeric" | "BinaryInteger" | "FixedWidthInteger" | "SignedInteger" | "UnsignedInteger" | "FloatingPoint" | "BinaryFloatingPoint"
    )
}

/// The numeric protocols the core declares (`stdlib/Numeric.swift`, #481): a constraint on one of
/// them names the core's trait, whose supertrait is the runtime's trait of the same name (so the
/// operators, literals and conversions keep working), and the core's extensions of them hang off
/// it. `AdditiveArithmetic`, `Numeric` and `SignedNumeric` stay the runtime's: the program's own
/// types conform to them. `Strideable` has no runtime trait (§2.16).
pub fn is_core_numeric_protocol(p: &str) -> bool {
    matches!(p, "Strideable" | "BinaryInteger" | "FixedWidthInteger" | "SignedInteger" | "UnsignedInteger" | "FloatingPoint" | "BinaryFloatingPoint")
}

/// The associated types of a numeric protocol the core declares, its inherited ones included.
pub fn core_numeric_assoc_types(p: &str) -> &'static [&'static str] {
    match p {
        "Strideable" | "FloatingPoint" | "BinaryFloatingPoint" => &["Stride"],
        "BinaryInteger" | "FixedWidthInteger" | "SignedInteger" | "UnsignedInteger" => &["Stride", "Magnitude"],
        _ => &[],
    }
}

impl Lcx<'_> {
    /// A protocol the core declares that the program's types conform to like a library's
    /// (`stdlib_core::SHARED_PROTOCOLS`), not one of the program's or a library's own.
    pub fn is_core_shared_protocol(&self, name: &str) -> bool {
        self.core_shared_protocols.contains(name)
    }

    /// The trait a numeric protocol lowers to: the core's (`::rustyswift_core::FloatingPoint`, or
    /// `crate::FloatingPoint` in the core itself) for those it declares, else the runtime's.
    pub fn numeric_trait_path(&self, proto: &str, sp: rustc_span::Span) -> r::Path {
        match (is_core_numeric_protocol(proto), self.with_core) {
            (true, true) => self.rb.global_path(&["rustyswift_core", proto], sp),
            (true, false) => self.rb.path(&["crate", proto], sp),
            (false, _) => self.rb.global_path(&["rustyswift_rt", proto], sp),
        }
    }

    /// Whether `p` names Swift's standard protocol: one the program does not declare itself, or
    /// one of the numeric protocols the core declares.
    pub fn is_std_protocol(&self, p: &str) -> bool {
        !self.ix.protocols.contains_key(p) || self.is_core_numeric_decl(p)
    }

    /// In the core, a declaration of one of the numeric protocols it declares
    /// ([`is_core_numeric_protocol`]): its extensions are lowered as the standard protocol's
    /// (`foreign_extension`), not as defaults of the declaration.
    pub fn is_core_numeric_decl(&self, name: &str) -> bool {
        !self.with_core && is_core_numeric_protocol(name) && self.ix.protocols.contains_key(name)
    }
}

/// The numeric protocols a primitive number conforms to.
pub fn numeric_protocols_of(ty: &str) -> &'static [&'static str] {
    match ty {
        "Double" | "Float" | "Float32" | "Float64" => &["AdditiveArithmetic", "Numeric", "SignedNumeric", "FloatingPoint", "BinaryFloatingPoint"],
        "UInt" | "UInt8" | "UInt16" | "UInt32" | "UInt64" => &["AdditiveArithmetic", "Numeric", "BinaryInteger", "FixedWidthInteger", "UnsignedInteger"],
        "Int" | "Int8" | "Int16" | "Int32" | "Int64" => &["AdditiveArithmetic", "Numeric", "SignedNumeric", "BinaryInteger", "FixedWidthInteger", "SignedInteger"],
        _ => &[],
    }
}

pub fn is_collection_protocol(p: &str) -> bool {
    matches!(p, "Collection" | "BidirectionalCollection" | "RandomAccessCollection" | "MutableCollection" | "RangeReplaceableCollection")
}

/// The runtime collection traits' methods (by their lowered names), each with the trait that
/// provides it: a program's own collection type reaches them by path,
/// `::rustyswift_rt::Collection::ts_count(&ring)`, since the traits are not in the prelude (#330).
const COLLECTION_METHODS: &[(&str, &[&str])] = &[
    (
        "Collection",
        &[
            "allSatisfy", "compactMap", "contains__where", "count__where", "distance__from_to", "dropFirst", "dropLast", "drop__while",
            "elementsEqual", "endIndex", "enumerated", "firstIndex__of", "firstIndex__where", "first__where", "flatMap", "forEach", "formIndex__after",
            "index___offsetBy", "index___offsetBy_limitedBy", "indices", "isEmpty", "makeIterator", "max__by", "min__by", "prefix",
            "index__after", "prefix__while", "reduce__into_", "reversed", "sorted", "sorted__by", "startIndex", "starts__with", "suffix", "ts_contains", "ts_count",
            "ts_dropFirst_1", "ts_dropLast_1", "ts_filter", "ts_first", "ts_map", "ts_max", "ts_min", "ts_reduce",
        ],
    ),
    ("BidirectionalCollection", &["formIndex__before", "index__before", "lastIndex__of", "lastIndex__where", "ts_last"]),
    ("MutableCollection", &["reverse", "sort__by", "swapAt", "ts_sort"]),
    // (every collection is a sequence; these are the sequence view's own algorithms)
    ("SequenceView", &["joined", "joined__separator", "lazy"]),
    (
        "RangeReplaceableCollection",
        &[
            "append__contentsOf", "insert___at", "insert__contentsOf_at", "popLast", "removeAll", "removeAll__where", "removeFirst",
            "removeLast", "removeSubrange", "remove__at", "replaceSubrange___with", "ts_append", "ts_removeFirst_1",
        ],
    ),
];

/// `Slice<Base>`, the runtime's slice of a program's own collection (`ring[a..<b]`, a
/// collection extension's `SubSequence`), when the program has no type of that name.
pub fn is_runtime_slice(ix: &crate::index::Index, name: &str) -> bool {
    name == "Slice" && !ix.types.contains(name)
}

/// `Slice<base>`.
pub fn slice_type(base: Type) -> Type {
    let span = base.span;
    Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Slice".into(), span }, generic_args: vec![base] }]), span }
}

/// The runtime collection trait providing `method` (a lowered name).
pub fn collection_method_trait(method: &str) -> Option<&'static str> {
    COLLECTION_METHODS.iter().find(|(_, ms)| ms.contains(&method)).map(|(t, _)| *t)
}

/// The runtime trait providing `method` (a lowered name) when `owner`, a type of the program,
/// declares a conformance to one of Swift's collection protocols (#330).
pub fn user_collection_trait(ix: &crate::index::Index, owner: &str, method: &str) -> Option<&'static str> {
    if !is_runtime_slice(ix, owner) && !ix.conformances.get(owner).is_some_and(|ps| ps.iter().any(|p| is_collection_protocol(p) && !ix.protocols.contains_key(p))) {
        return None;
    }
    COLLECTION_METHODS.iter().find(|(_, ms)| ms.contains(&method)).map(|(t, _)| *t)
}

/// Rust std method names that a standard type reached by an extension trait already has, as an
/// inherent method or through a std trait (`Iterator::sum` on a range, `Vec::len`, `i64::pow`).
/// Rust picks those over the extension trait's method, so a program's extension member with one
/// of these names is declared and called as `ts_<name>` (#347).
pub const STD_METHOD_NAMES: &[&str] = &[
    // `Iterator` (ranges are iterators)
    "all", "any", "by_ref", "chain", "cmp", "collect", "cycle", "enumerate", "eq", "find", "flatten", "fold", "fuse", "ge", "gt",
    "inspect", "le", "len", "lt", "ne", "next", "nth", "partial_cmp", "peekable", "position", "product", "rev", "skip", "step_by",
    "sum", "take", "zip",
    // slices, `Vec`, `str`, `String`, maps and ranges
    "as_slice", "as_str", "bytes", "chars", "chunks", "clear", "concat", "contains_key", "dedup", "drain", "end", "ends_with",
    "entry", "extend", "fill", "get", "is_empty", "iter", "join", "lines", "parse", "pop", "push", "repeat", "replace", "retain",
    "split", "start", "starts_with", "swap", "to_lowercase", "to_uppercase", "to_vec", "trim", "truncate", "windows",
    // numbers
    "abs", "ceil", "clamp", "cos", "exp", "floor", "ln", "pow", "signum", "sin", "sqrt", "tan",
    // std traits every value has
    "clone", "to_owned", "to_string",
];

/// The lowered name of a program's method `mangled` declared in an extension of `owner`: `ts_sum`
/// for an `extension Sequence` member `sum()`, which Rust would resolve to `Iterator::sum` on a
/// range; `None` keeps the usual name (#347).
pub fn std_collision_name(ix: &crate::index::Index, owner: &str, mangled: &str) -> Option<String> {
    let foreign = !owner.is_empty() && !ix.types.contains(owner) && !ix.external.contains(owner);
    (foreign && STD_METHOD_NAMES.contains(&mangled)).then(|| format!("ts_{mangled}"))
}

/// Does the program's `extension Sequence` declare a member `mangled` (base name `base`) that one of
/// its collection-protocol extensions declares too? Both extension traits apply to a collection,
/// and Rust would call the pair ambiguous, so the Sequence one is lowered as `ts_seq_<name>` and a
/// call picks by the receiver's static type: a collection's is the Collection one, as in Swift (#372).
pub fn sequence_twin(ix: &crate::index::Index, base: &str, mangled: &str) -> bool {
    if ix.protocols.contains_key("Sequence") {
        return false;
    }
    let Some(v) = ix.methods_by_base.get(base) else { return false };
    v.iter().any(|(o, f)| o == "Sequence" && f.mangled == mangled)
        && v.iter().any(|(o, f)| is_collection_protocol(o) && !ix.protocols.contains_key(o) && f.mangled == mangled)
}

/// A [`sequence_twin`] whose members can be chosen through `::rustyswift_rt::TwinProbe` (#384): none
/// is `mutating` or `static`, and none names `Self` in its signature (the probe's impls forward
/// to the extension traits with the same signature).
pub fn twin_probe(ix: &crate::index::Index, base: &str, mangled: &str) -> bool {
    if !sequence_twin(ix, base, mangled) {
        return false;
    }
    let Some(v) = ix.methods_by_base.get(base) else { return false };
    v.iter()
        .filter(|(o, f)| (o == "Sequence" || is_collection_protocol(o)) && f.mangled == mangled)
        .all(|(_, f)| !f.mutating && !f.is_static && !f.param_types.iter().chain(f.ret.iter()).any(mentions_self))
}

pub(super) fn mentions_self(t: &rustyswift_syntax::ast::Type) -> bool {
    use rustyswift_syntax::ast::TypeKind as K;
    match &t.kind {
        K::SelfType => true,
        K::Path(segs) => segs.iter().any(|s| s.name.name == "Self" || s.generic_args.iter().any(mentions_self)),
        K::Array(x) | K::Optional(x) => mentions_self(x),
        K::Dictionary(k, v) => mentions_self(k) || mentions_self(v),
        K::Tuple(xs, _) => xs.iter().any(mentions_self),
        K::Function { params, ret, .. } => params.iter().any(mentions_self) || mentions_self(ret),
        _ => false,
    }
}

/// Does `t` use `Self` itself (`Self`, `[Self]`), not only one of its associated types
/// (`Self.Item`, which `dyn P<Item = …>` names)?
pub(super) fn mentions_self_value(t: &rustyswift_syntax::ast::Type) -> bool {
    use rustyswift_syntax::ast::TypeKind as K;
    match &t.kind {
        K::SelfType => true,
        K::Path(segs) if segs.len() > 1 && segs[0].name.name == "Self" => segs.iter().any(|s| s.generic_args.iter().any(mentions_self_value)),
        K::Path(segs) => segs.iter().any(|s| s.name.name == "Self" || s.generic_args.iter().any(mentions_self_value)),
        K::Array(x) | K::Optional(x) => mentions_self_value(x),
        K::Dictionary(k, v) => mentions_self_value(k) || mentions_self_value(v),
        K::Tuple(xs, _) => xs.iter().any(mentions_self_value),
        K::Function { params, ret, .. } => params.iter().any(mentions_self_value) || mentions_self_value(ret),
        _ => false,
    }
}

/// Swift's "invalid redeclaration" for the `let`s and `var`s of one scope (a statement list, or
/// the top level) that declare a name twice: Rust would let the second shadow the first.
pub fn redeclared_vars<'a>(items: impl Iterator<Item = &'a Item>) -> Vec<rustyswift_syntax::Diagnostic> {
    let mut seen: crate::fx::HashMap<&str, rustyswift_syntax::Span> = Default::default();
    let mut out = vec![];
    for it in items {
        let ItemKind::Var(v) = &it.kind else { continue };
        let mut names = vec![];
        pattern_names(&v.pattern, &mut names);
        for id in names {
            match seen.get(id.name.as_str()) {
                // (a declaration a pass copied keeps its span: not the program's second one)
                Some(prev) if *prev != id.span => out.push(
                    rustyswift_syntax::Diagnostic::error(id.span, format!("invalid redeclaration of `{}`", id.name))
                        .with_label(*prev, format!("`{}` previously declared here", id.name)),
                ),
                Some(_) => {}
                None => {
                    seen.insert(&id.name, id.span);
                }
            }
        }
    }
    out
}

/// Swift's "missing return in global function expected to return 'Int'": a function, method or
/// getter with a result whose body can reach its end, reported at its closing brace (Rust's
/// E0308 points at the result type and names `Void`). Only what certainly reaches the end is
/// reported: a loop, a `fallthrough` or a labeled statement at the end is left to rustc.
pub fn missing_returns(items: &[Item]) -> Vec<rustyswift_syntax::Diagnostic> {
    // the program's never-returning functions (`func fail() -> Never`)
    let mut never: crate::fx::HashSet<String> = ["fatalError", "preconditionFailure", "exit", "abort"].iter().map(|s| s.to_string()).collect();
    fn collect_never(items: &[Item], out: &mut crate::fx::HashSet<String>) {
        for it in items {
            match &it.kind {
                ItemKind::Func(f) if f.ret.as_ref().is_some_and(|t| crate::index::type_head_name(t).as_deref() == Some("Never")) => {
                    out.insert(f.name.name.clone());
                }
                ItemKind::Struct(d) | ItemKind::Class(d) => collect_never(&d.members, out),
                ItemKind::Enum(d) => collect_never(&d.members, out),
                ItemKind::Extension(d) => collect_never(&d.members, out),
                _ => {}
            }
        }
    }
    collect_never(items, &mut never);
    let mut out = vec![];
    check_returns(items, None, &never, &mut out);
    out
}

fn check_returns(items: &[Item], owner: Option<&str>, never: &crate::fx::HashSet<String>, out: &mut Vec<rustyswift_syntax::Diagnostic>) {
    for it in items {
        let (kind, ret, body) = match &it.kind {
            ItemKind::Func(f) => {
                // (a result builder's body has no `return`s)
                if it.attrs.iter().any(|a| a.name.name.starts_with(|c: char| c.is_ascii_uppercase())) {
                    continue;
                }
                let kind = if !f.name.name.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
                    "operator function"
                } else if owner.is_none() {
                    "global function"
                } else if it.mods.is_static {
                    "static method"
                } else {
                    "instance method"
                };
                (kind, f.ret.as_ref(), f.body.as_ref())
            }
            ItemKind::Var(v) if v.setter.is_none() && !it.attrs.iter().any(|a| a.name.name.starts_with(|c: char| c.is_ascii_uppercase())) => ("getter", v.ty.as_ref(), v.getter.as_ref()),
            ItemKind::Struct(d) | ItemKind::Class(d) => {
                check_returns(&d.members, Some(&d.name.name), never, out);
                continue;
            }
            ItemKind::Enum(d) => {
                check_returns(&d.members, Some(&d.name.name), never, out);
                continue;
            }
            ItemKind::Extension(d) => {
                check_returns(&d.members, Some("extension"), never, out);
                continue;
            }
            _ => continue,
        };
        let (Some(ret), Some(body)) = (ret, body) else { continue };
        let returns_nothing = match &ret.kind {
            TypeKind::Tuple(ts, _) => ts.is_empty(),
            TypeKind::Path(segs) => segs.len() == 1 && matches!(segs[0].name.name.as_str(), "Void" | "Never"),
            _ => false,
        };
        // (a body of one expression returns it; an `if` without a final `else` is no expression)
        let single_expr = matches!(body.stmts.as_slice(), [s] if matches!(&s.kind, StmtKind::Expr(e) if !is_partial_if(e)));
        if returns_nothing || body.span.hi <= body.span.lo || single_expr {
            continue;
        }
        if falls_through(&body.stmts, never) {
            // (at the closing brace; at the last statement when it is an expression whose value
            // was left unused, as Swift reports it)
            let brace = match body.stmts.last().map(|s| &s.kind) {
                // (a free function's call, like `print(x)`, is most likely a `Void` one)
                Some(StmtKind::Expr(e))
                    if !matches!(&e.kind, ExprKind::If(_) | ExprKind::Switch(_) | ExprKind::Assign(..))
                        && !matches!(&e.kind, ExprKind::Call(c, _) if matches!(c.kind, ExprKind::Ident(..))) =>
                {
                    e.span
                }
                _ => rustyswift_syntax::Span::new(body.span.hi - 1, body.span.hi),
            };
            let ty = globals::type_source(ret);
            out.push(rustyswift_syntax::Diagnostic::error(brace, format!("missing return in {kind} expected to return `{ty}`")).with_note("add a `return` of the result before the end of the body"));
        }
    }
}

/// Does running `stmts` certainly reach their end (no `return`, `throw` or never-returning call
/// on every path)? `false` when unsure.
fn falls_through(stmts: &[Stmt], never: &crate::fx::HashSet<String>) -> bool {
    // (a `return` before the last statement ends the body too)
    stmts.iter().all(|s| stmt_falls_through(s, never))
}

fn stmt_falls_through(s: &Stmt, never: &crate::fx::HashSet<String>) -> bool {
    match &s.kind {
        StmtKind::Return(_) | StmtKind::Throw(_) | StmtKind::Break(_) | StmtKind::Continue(_) | StmtKind::Fallthrough => false,
        StmtKind::Expr(e) => expr_falls_through(e, never),
        StmtKind::Do { body, catches } => falls_through(&body.stmts, never) || catches.iter().any(|c| falls_through(&c.body.stmts, never)),
        StmtKind::Item(_) | StmtKind::Guard { .. } | StmtKind::For { .. } => true,
        // (a loop ends unless it is `while true`, which only a `break` ends)
        StmtKind::While { conds, .. } => !matches!(conds.as_slice(), [Condition::Expr(e)] if matches!(e.kind, ExprKind::Bool(true))),
        StmtKind::Repeat { cond, .. } => !matches!(cond.kind, ExprKind::Bool(true)),
        StmtKind::Defer(_) => true,
        StmtKind::Labeled(..) => false,
    }
}

/// Whether `e` is an `if` chain with no final `else`, which is a statement, not an expression.
fn is_partial_if(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::If(x) => match &x.else_branch {
            None => true,
            Some(ElseBranch::Block(_)) => false,
            Some(ElseBranch::If(e)) => is_partial_if(e),
        },
        _ => false,
    }
}

fn expr_falls_through(e: &Expr, never: &crate::fx::HashSet<String>) -> bool {
    match &e.kind {
        ExprKind::If(x) => {
            falls_through(&x.then_block.stmts, never)
                || match &x.else_branch {
                    None => true,
                    Some(ElseBranch::Block(b)) => falls_through(&b.stmts, never),
                    Some(ElseBranch::If(e)) => expr_falls_through(e, never),
                }
        }
        ExprKind::Switch(sw) => sw.cases.iter().any(|c| falls_through(&c.body, never)),
        ExprKind::Try(_, x) | ExprKind::Await(x) | ExprKind::Paren(x) => expr_falls_through(x, never),
        ExprKind::Call(callee, _) => match &callee.kind {
            ExprKind::Ident(id, _) => !never.contains(&id.name),
            ExprKind::Member(_, m) => !never.contains(&m.name),
            _ => false,
        },
        ExprKind::Error => false,
        _ => true,
    }
}

/// The names a declaration's pattern binds: `x`, or each of `(a, b)`.
fn pattern_names<'a>(p: &'a Pattern, out: &mut Vec<&'a Ident>) {
    match &p.kind {
        PatternKind::Ident(id) if id.name != "_" => out.push(id),
        PatternKind::Tuple(ps) => ps.iter().for_each(|p| pattern_names(p, out)),
        PatternKind::Typed(p, _) => pattern_names(p, out),
        _ => {}
    }
}

/// The text types whose extensions the program may give a member of the same name. A `Substring`
/// is a `String` in the lowering, so each extension is a trait implemented for `String`, and Rust
/// would call a call of the member ambiguous; Swift picks the receiver's static type's member.
const TEXT_EXT_OWNERS: [&str; 3] = ["String", "Substring", "StringProtocol"];

/// The text types (`TEXT_EXT_OWNERS`) whose extensions declare the member `mangled` (base name
/// `base`): a method, or a computed property.
pub fn text_ext_owners(ix: &crate::index::Index, _base: &str, mangled: &str) -> Vec<&'static str> {
    TEXT_EXT_OWNERS.into_iter().filter(|o| ix.text_ext_members.contains(&(o.to_string(), mangled.to_string()))).collect()
}

/// The lowered name of the member `mangled` (base name `base`) of an `extension String` or
/// `extension Substring` when another text type's extension (`extension StringProtocol`)
/// declares one with the same name: `ts_Substring_shout`. A call picks by the receiver's static
/// type (`text_ext_pick`); the `StringProtocol` member keeps its name.
pub fn text_ext_name(ix: &crate::index::Index, owner: &str, base: &str, mangled: &str) -> Option<String> {
    if !matches!(owner, "String" | "Substring") {
        return None;
    }
    let owners = text_ext_owners(ix, base, mangled);
    (owners.len() > 1 && owners.contains(&owner)).then(|| format!("ts_{owner}_{mangled}"))
}

/// The member of the extensions `text_ext_owners` names that Swift calls on a receiver of static
/// type `recv` (`String` or `Substring`): its own type's, else `StringProtocol`'s. `None` when
/// only one text type declares it, or the receiver's type has none.
pub fn text_ext_pick(ix: &crate::index::Index, recv: &str, base: &str, mangled: &str) -> Option<String> {
    let owners = text_ext_owners(ix, base, mangled);
    if owners.len() < 2 {
        return None;
    }
    if owners.contains(&recv) {
        return text_ext_name(ix, recv, base, mangled).or_else(|| Some(expr::rename_method(mangled).to_string()));
    }
    owners.contains(&"StringProtocol").then(|| expr::rename_method(mangled).to_string())
}

/// The lowered name of a method `mangled` (base name `base`) that the program declares in an
/// extension of the standard type `owner` (`extension String`) when its `extension Collection`
/// or `extension Sequence` declares one with the same name: `ts_String_describe`. Both extension
/// traits apply to a String, and Rust would call the pair ambiguous; Swift picks the more
/// specific type's member (#358).
pub fn shadowing_ext_name(ix: &crate::index::Index, owner: &str, base: &str, mangled: &str) -> Option<String> {
    let proto = |o: &str| (o == "Sequence" || is_collection_protocol(o)) && !ix.protocols.contains_key(o);
    if owner.is_empty() || ix.types.contains(owner) || ix.external.contains(owner) || proto(owner) {
        return None;
    }
    let shadowed = ix.methods_by_base.get(base).is_some_and(|v| v.iter().any(|(o, f)| f.mangled == mangled && proto(o)));
    shadowed.then(|| format!("ts_{owner}_{mangled}"))
}
