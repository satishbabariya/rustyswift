//! The rustyswift syntax tree.
//!
//! Swift-shaped (labels, `guard`, `switch`, trailing closures are all still visible here);
//! the `rustyswiftc` crate lowers it to `rustc_ast`. Every node carries a [`Span`] of byte
//! offsets into the source file.

use crate::span::Span;

#[derive(Clone, Debug, PartialEq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct File {
    pub items: Vec<Item>,
    pub span: Span,
    /// the source ranges that conditional compilation leaves out: the `#if` / `#elseif` /
    /// `#else` / `#endif` directives and the inactive branches, sorted (the module interface
    /// copies declarations' text without them)
    pub inactive: Vec<Span>,
    /// a function type with a global actor (`@MainActor () -> Void`) is written somewhere: calls
    /// of function values are then checked for isolation (rustyswiftc's `isolation.rs`)
    pub actor_fn_types: bool,
}

// ───────────────────────────────────────────────────────────── declarations

#[derive(Clone, Debug)]
pub struct Attribute {
    /// `derive` in `@derive(Debug, Clone)`; `tokio` in `@tokio.main`
    pub name: Ident,
    /// the whole dotted name: `[tokio, main]` for `@tokio.main` (`[name]` when not dotted)
    pub path: Vec<Ident>,
    /// the arguments that are plain identifiers (`Debug`, `Clone` in `@derive(Debug, Clone)`)
    pub args: Vec<Ident>,
    /// every argument, if the attribute has parentheses (see [`AttrArg`])
    pub meta: Option<Vec<AttrArg>>,
    /// the arguments of a capitalized attribute, parsed as a call's: a property wrapper's
    /// initializer arguments (`@Clamped(0...100)`); `meta` is `None` then
    pub call_args: Option<Vec<Arg>>,
    /// `@ArrayBuilder<Int>`: the generic arguments of a capitalized attribute that names a
    /// generic type (a result builder)
    pub generic_args: Vec<Type>,
    pub span: Span,
}

/// An argument of an attribute, as Rust attribute syntax spells it after lowering:
/// `@serde(rename: "id", default)` is `#[serde(rename = "id", default)]`.
#[derive(Clone, Debug)]
pub enum AttrArg {
    /// `Debug`, `serde.Serialize` (a path, `::`-separated in Rust)
    Path(Vec<Ident>),
    /// `"text"`, `1`, `2.5`, `true` (with the literal's source spelling)
    Lit(AttrLit),
    /// `rename: "id"` → `rename = "id"`
    Labeled(Ident, Box<AttrArg>),
    /// `rename(serialize: "a")` → `rename(serialize = "a")`
    Call(Vec<Ident>, Vec<AttrArg>, Span),
}

#[derive(Clone, Debug)]
pub enum AttrLitKind {
    Str(String),
    Int(String),
    Float(String),
    Bool(bool),
}

#[derive(Clone, Debug)]
pub struct AttrLit {
    pub kind: AttrLitKind,
    pub span: Span,
}

impl AttrArg {
    pub fn span(&self) -> Span {
        match self {
            AttrArg::Path(p) => p.first().map_or(Span::DUMMY, |f| f.span.to(p.last().unwrap().span)),
            AttrArg::Lit(l) => l.span,
            AttrArg::Labeled(id, v) => id.span.to(v.span()),
            AttrArg::Call(_, _, sp) => *sp,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Default,
    Public,
    Internal,
    Private,
    FilePrivate,
}

#[derive(Clone, Debug, Default)]
pub struct Modifiers {
    /// `static` or `class` (a type member)
    pub is_static: bool,
    /// `class func` / `class var`: a type member that subclasses can override (`is_static` too)
    pub is_class: bool,
    pub is_mutating: bool,
    /// `consuming func` (receiver taken by value)
    pub is_consuming: bool,
    /// `borrowing func` (explicit, same as default)
    pub is_borrowing: bool,
    pub is_indirect: bool,
    /// `prefix func -` (operator functions)
    pub is_prefix: bool,
    /// `postfix func °` (custom operator functions)
    pub is_postfix: bool,
    /// `final` (a class that cannot be subclassed, or a member that cannot be overridden)
    pub is_final: bool,
    /// `convenience init`
    pub is_convenience: bool,
    /// `weak` / `unowned` / `unowned(unsafe)` on a stored property
    pub ownership: Option<RefOwnership>,
    /// `override` / `required` / `open`, each with its span, in source order
    pub subclassing: Vec<(String, Span)>,
    /// `async let` (a child task computes the value)
    pub is_async: bool,
    /// `actor A { … }` (the item is a `Class`)
    pub is_actor: bool,
    /// `nonisolated func` / `nonisolated let` in an actor
    pub is_nonisolated: bool,
    /// `nonisolated(unsafe) var` (`is_nonisolated` too): concurrency-safety checks are off
    pub nonisolated_unsafe: bool,
    /// `class C: @unchecked Sendable`, with the attribute's span
    pub unchecked_sendable: Option<Span>,
    /// `lazy var` (a stored property computed when first read), with the modifier's span
    pub lazy: Option<Span>,
}

impl Modifiers {
    /// The span of subclassing modifier `m` (`override`, `required`, `open`), if written.
    pub fn subclassing_mod(&self, m: &str) -> Option<Span> {
        self.subclassing.iter().find(|(n, _)| n == m).map(|(_, s)| *s)
    }
}

/// The reference ownership of a class-typed stored property or capture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefOwnership {
    Weak,
    Unowned,
    UnownedUnsafe,
}

/// A top-level or member item. Top-level statements are allowed too (they form `main`).
#[derive(Clone, Debug)]
pub struct Item {
    pub attrs: Vec<Attribute>,
    pub vis: Visibility,
    pub mods: Modifiers,
    pub kind: ItemKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum ItemKind {
    Import(Vec<Ident>),
    Func(FuncDecl),
    Init(InitDecl),
    /// `let`/`var` at top level or as a stored/computed property inside a type.
    Var(VarDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Protocol(ProtocolDecl),
    Extension(ExtensionDecl),
    TypeAlias(TypeAliasDecl),
    /// An `associatedtype` requirement inside a protocol.
    AssociatedType(AssociatedTypeDecl),
    /// A top-level statement (only meaningful at file scope).
    Stmt(Stmt),
    /// `subscript(i: Int) -> T { get { … } set { … } }`
    Subscript(SubscriptDecl),
    /// `[final] class C: P { … }` (a reference type; see `docs/design/classes.md`)
    Class(StructDecl),
    /// `deinit { … }` inside a class
    Deinit(Block),
}

#[derive(Clone, Debug)]
pub struct SubscriptDecl {
    pub generics: Generics,
    /// subscript parameters are unlabeled unless an explicit label is written
    pub params: Vec<Param>,
    pub ret: Type,
    pub getter: Option<Block>,
    pub setter: Option<Accessor>,
    /// a protocol requirement written `{ get set }`
    pub settable_requirement: bool,
    pub kw_span: Span,
}

/// `set(v) { … }`, `willSet { … }`, `didSet(old) { … }`
#[derive(Clone, Debug)]
pub struct Accessor {
    /// the explicit parameter name, if written (`newValue` / `oldValue` otherwise)
    pub param: Option<Ident>,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct FuncDecl {
    pub name: Ident,
    pub generics: Generics,
    pub params: Vec<Param>,
    pub effects: Effects,
    pub ret: Option<Type>,
    /// `None` for protocol requirements.
    pub body: Option<Block>,
}

#[derive(Clone, Debug)]
pub struct InitDecl {
    /// `init?`
    pub failable: bool,
    pub generics: Generics,
    pub params: Vec<Param>,
    pub effects: Effects,
    pub body: Option<Block>,
    /// span of the `init` keyword
    pub kw_span: Span,
    /// the base of the Rust name when initializers of one type are overloaded by parameter type
    /// (`init_ts` + a hash, set by rustyswiftc's overload pass, #326); `init` otherwise
    pub rust_base: Option<String>,
}

/// The parameter type of an `inout` parameter in a function type, `(inout T) -> Void`: the path
/// type `inout·<T>` (`·` is not a character a program can write).
pub const INOUT_TYPE: &str = "inout·";
/// The parameter type of a `borrowing` parameter in a function type, `(borrowing T) -> Bool`: the
/// path type `borrowing·<T>`, a `&T` (only in the standard library).
pub const BORROWING_TYPE: &str = "borrowing·";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamMode {
    Owned,
    Borrowing,
    Consuming,
    Inout,
}

#[derive(Clone, Debug)]
pub struct Param {
    /// Argument label. `None` means `_` (unlabeled). When the source omits a separate
    /// label (`func f(x: Int)`) the label equals the local name.
    pub label: Option<Ident>,
    /// Local binding name; `None` for `_`.
    pub name: Option<Ident>,
    pub mode: ParamMode,
    pub ty: Type,
    pub default: Option<Expr>,
    /// `xs: Int...`: `ty` is already the array type `[Int]`
    pub variadic: bool,
    /// `@escaping`: a function-typed parameter that may be stored or returned
    pub escaping: bool,
    /// `@autoclosure`: a call's argument is wrapped in a closure (`() -> T`), so it is
    /// evaluated only when, and each time, the function calls it
    pub autoclosure: bool,
    /// `@HTMLBuilder _ content: () -> [Node]`: the result builder (SE-0289) the attribute before
    /// the parameter's name names, as a type (`@ArrayBuilder<Int>`)
    pub builder: Option<Type>,
    /// `c: isolated Counter` (SE-0313): the function is isolated to the actor `c` is
    pub isolated: bool,
    /// `b: sending Box` (SE-0430): the argument's region is sent to the callee, and the
    /// parameter is a value nothing else holds (region isolation, `lower/region.rs`)
    pub sending: bool,
    pub span: Span,
}

#[derive(Clone, Debug, Default)]
pub struct Effects {
    pub is_async: bool,
    /// `throws` → `Some(None)`, `throws(E)` → `Some(Some(E))`
    pub throws: Option<Option<Box<Type>>>,
    /// `rethrows`: `throws` is `Some(None)` too; a call without `try` cannot fail
    pub rethrows: bool,
    /// a function type's global actor: `@MainActor () -> Void` (never set on a declaration,
    /// whose attributes say it)
    pub global_actor: Option<String>,
    /// `@Sendable` on a function type (`@Sendable () -> Int`). Not an effect, but it travels
    /// with the function type as the effects do; always `false` on a declaration's effects.
    pub sendable: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Generics {
    pub params: Vec<GenericParam>,
    pub where_clause: Vec<Requirement>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct GenericParam {
    pub name: Ident,
    /// `T: A & B` → [A, B]
    pub bounds: Vec<Type>,
}

#[derive(Clone, Debug)]
pub enum Requirement {
    /// `T: P & Q`
    Conforms(Type, Vec<Type>),
    /// `T.Item == Int`
    SameType(Type, Type),
}

#[derive(Clone, Debug)]
pub struct VarDecl {
    pub is_let: bool,
    pub pattern: Pattern,
    pub ty: Option<Type>,
    pub init: Option<Expr>,
    /// computed property body (`var area: Double { w * h }` or `{ get { … } }`)
    pub getter: Option<Block>,
    /// computed property `set { … }`
    pub setter: Option<Accessor>,
    /// stored property observers
    pub will_set: Option<Accessor>,
    pub did_set: Option<Accessor>,
    /// protocol requirement `{ get set }`
    pub settable: bool,
}

#[derive(Clone, Debug)]
pub struct StructDecl {
    pub name: Ident,
    pub generics: Generics,
    pub inherits: Vec<Type>,
    pub members: Vec<Item>,
}

#[derive(Clone, Debug)]
pub struct EnumDecl {
    pub name: Ident,
    pub generics: Generics,
    pub inherits: Vec<Type>,
    pub cases: Vec<EnumCase>,
    /// non-case members (methods, computed properties, …)
    pub members: Vec<Item>,
}

#[derive(Clone, Debug)]
pub struct EnumCase {
    pub name: Ident,
    pub indirect: bool,
    /// payload; `None` = no parentheses
    pub payload: Option<Vec<CaseParam>>,
    /// raw value `= 1`
    pub raw_value: Option<Expr>,
    /// `@serde(rename: "x") case a` (each case of `case a, b` gets them)
    pub attrs: Vec<Attribute>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct CaseParam {
    pub label: Option<Ident>,
    pub ty: Type,
}

#[derive(Clone, Debug)]
pub struct ProtocolDecl {
    pub name: Ident,
    /// primary associated types: `protocol Container<Item>`
    pub primary: Vec<Ident>,
    pub inherits: Vec<Type>,
    pub where_clause: Vec<Requirement>,
    /// Func (body None or default), Init, Var (property requirement), AssociatedType
    pub members: Vec<Item>,
}

#[derive(Clone, Debug)]
pub struct AssociatedTypeDecl {
    pub name: Ident,
    pub bounds: Vec<Type>,
    pub default: Option<Type>,
}

#[derive(Clone, Debug)]
pub struct ExtensionDecl {
    pub ty: Type,
    pub inherits: Vec<Type>,
    pub where_clause: Vec<Requirement>,
    pub members: Vec<Item>,
}

#[derive(Clone, Debug)]
pub struct TypeAliasDecl {
    pub name: Ident,
    pub generics: Generics,
    pub ty: Type,
}

// ───────────────────────────────────────────────────────────── types

#[derive(Clone, Debug)]
pub struct Type {
    pub kind: TypeKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum TypeKind {
    /// `Foo`, `Foo<Int>`, `T.Element`, `Swift.Int` – segments with optional generic args
    Path(Vec<PathSegment>),
    /// `Self`
    SelfType,
    /// `[T]`
    Array(Box<Type>),
    /// `[K: V]`
    Dictionary(Box<Type>, Box<Type>),
    /// `T?`
    Optional(Box<Type>),
    /// `(A, B)`; `()` is the empty tuple. A single parenthesised type `(T)` is just `T`.
    /// The second list holds the element labels of `(min: Int, max: Int)`; it is empty when
    /// no element is labeled.
    Tuple(Vec<Type>, Vec<Option<String>>),
    /// `(A, B) throws -> R`
    Function { params: Vec<Type>, effects: Effects, ret: Box<Type> },
    /// `some P & Q`
    Some(Vec<Type>),
    /// `any P & Q`
    Any(Vec<Type>),
    /// `P & Q` (composition outside some/any; e.g. in inheritance/bounds)
    Composition(Vec<Type>),
    /// `~Copyable`
    Suppressed(Box<Type>),
    /// `_` placeholder
    Infer,
}

#[derive(Clone, Debug)]
pub struct PathSegment {
    pub name: Ident,
    pub generic_args: Vec<Type>,
}

// ───────────────────────────────────────────────────────────── statements

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum StmtKind {
    /// local declaration: `let`/`var`, nested `func`, `struct` …
    Item(Box<Item>),
    Expr(Expr),
    Return(Option<Expr>),
    Throw(Expr),
    Break(Option<Ident>),
    Continue(Option<Ident>),
    Guard { conds: Vec<Condition>, else_block: Block },
    While { label: Option<Ident>, conds: Vec<Condition>, body: Block },
    Repeat { label: Option<Ident>, body: Block, cond: Expr },
    /// `is_case`: `for case <refutable pattern> in seq` (non-matching elements are skipped);
    /// `is_await`: `for await x in s` / `for try await x in s`, with `seq` = `await s` /
    /// `try await s` (`for x in await f()` iterates an awaited value: `is_await` is false)
    For { label: Option<Ident>, is_case: bool, is_await: bool, pattern: Pattern, seq: Expr, where_clause: Option<Expr>, body: Block },
    /// `fallthrough` (the last statement of a `switch` case)
    Fallthrough,
    Do { body: Block, catches: Vec<CatchClause> },
    /// `defer { }` (parsed; lowering may reject)
    Defer(Block),
    /// a labeled `if`/`switch`/`do`: `outer: switch x { … }`
    Labeled(Ident, Box<Stmt>),
}

#[derive(Clone, Debug)]
pub struct CatchClause {
    /// `catch` alone → empty (binds `error`); `catch let e`, `catch .x, .y` → the patterns
    pub patterns: Vec<Pattern>,
    pub where_clause: Option<Expr>,
    pub body: Block,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Condition {
    Expr(Expr),
    /// `let x = e`, `var x: T = e`, or shorthand `let x` (init None)
    OptionalBinding { is_let: bool, pattern: Pattern, ty: Option<Type>, init: Option<Expr>, span: Span },
    /// `case .some(let x) = e`
    Case { pattern: Pattern, init: Expr, span: Span },
}

// ───────────────────────────────────────────────────────────── expressions

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add, Sub, Mul, Div, Rem,
    BitAnd, BitOr, BitXor, Shl, Shr,
    Eq, Ne, Lt, Le, Gt, Ge,
    And, Or,
    /// `??`
    NilCoalesce,
    /// `..<`
    RangeHalfOpen,
    /// `...`
    RangeClosed,
    /// overflow operators `&+`, `&-`, `&*` (wrapping) and `&<<`, `&>>` (masking shifts)
    WrapAdd, WrapSub, WrapMul, MaskShl, MaskShr,
    /// identity operators `===`, `!==` (class references)
    Identical, NotIdentical,
    /// pattern match `~=` (`(1...5) ~= x`)
    PatternMatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
    Assign,
    Add, Sub, Mul, Div, Rem, BitAnd, BitOr, BitXor, Shl, Shr,
    /// `&+=`, `&-=`, `&*=`
    WrapAdd, WrapSub, WrapMul,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    /// `-x`
    Neg,
    /// `!x`
    Not,
    /// `~x`
    BitNot,
    /// `+x`
    Plus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TryKind {
    Plain,
    /// `try?`
    Optional,
    /// `try!`
    Force,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastKind {
    /// `as`
    As,
    /// `as?`
    AsOptional,
    /// `as!`
    AsForce,
    /// `is`
    Is,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnershipOp {
    Consume,
    Copy,
    Borrow,
}

#[derive(Clone, Debug)]
pub enum StrPart {
    /// literal text, escapes already **decoded** (real characters)
    Lit(String),
    /// `\(expr)`
    Interp(Expr),
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    /// integer literal text with `_` removed, prefix kept (`0x1F`)
    Int(String),
    /// float literal text with `_` removed
    Float(String),
    /// string literal: one `Lit` part when there is no interpolation
    Str(Vec<StrPart>),
    Char(char),
    Bool(bool),
    Nil,
    /// identifier reference, possibly with explicit generic args `Array<Int>`
    Ident(Ident, Vec<Type>),
    SelfValue,
    /// `super` (only as the base of a member access or subscript: `super.m()`, `super.init(…)`)
    Super,
    /// `Self` in expression position (`Self(x: 1)`, `Self.make()`)
    SelfType,
    /// `$0`, `$1`
    Dollar(u32, Span),
    /// `_` (only valid as assignment target `_ = f()`)
    Discard,
    /// `.foo` implicit member
    ImplicitMember(Ident),
    /// `base.name` (also `base.0` – name is "0")
    Member(Box<Expr>, Ident),
    /// explicit generic arguments after a dotted path: `std.collections.BTreeMap<String, Int>`,
    /// `mpsc.channel<Int>` (the base is a `Member` chain of plain names, #442)
    Specialize(Box<Expr>, Vec<Type>),
    /// `callee(args)` plus trailing closures already appended to `args`
    Call(Box<Expr>, Vec<Arg>),
    /// `base[args]`
    Subscript(Box<Expr>, Vec<Arg>),
    /// `x!`
    ForceUnwrap(Box<Expr>),
    /// `x?` optional chaining marker (v0 lowering rejects)
    OptionalChain(Box<Expr>),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Assign(AssignOp, Box<Expr>, Box<Expr>),
    Ternary(Box<Expr>, Box<Expr>, Box<Expr>),
    /// `x as T`, `x is T`
    Cast(Box<Expr>, CastKind, Type),
    /// `&x` (inout argument)
    InOut(Box<Expr>),
    Try(TryKind, Box<Expr>),
    Await(Box<Expr>),
    Ownership(OwnershipOp, Box<Expr>),
    /// `(a, b)` – labels allowed but positional; `()` is unit
    Tuple(Vec<Arg>),
    /// `(e)`
    Paren(Box<Expr>),
    Array(Vec<Expr>),
    /// `[k: v]`; `[:]` is empty
    Dictionary(Vec<(Expr, Expr)>),
    Closure(Box<Closure>),
    /// an operator used as a function value: `reduce(0, +)`, `sorted(by: <)`
    OperatorRef(BinOp),
    /// `if` used as an expression (also the statement form)
    If(Box<IfExpr>),
    Switch(Box<SwitchExpr>),
    /// `a..<`, `...b` style one-sided ranges: (lo, hi, closed)
    Range(Option<Box<Expr>>, Option<Box<Expr>>, bool),
    /// `#name`, `#path.name` (#427): a Rust macro, called as the callee of a `Call`
    /// (`#vec(1, 2)`, `#serde_json.json(x)`), or one of Swift's own forms (`#line`, `#function`)
    Macro(MacroName),
    /// `case <pattern>`, an argument of a Rust macro that takes a pattern (`#matches(x, case .a)`)
    CasePattern(Box<Pattern>),
    /// placeholder produced after a syntax error
    Error,
}

/// The name after `#` (#427).
#[derive(Clone, Debug)]
pub struct MacroName {
    /// `#std.vec`: `std`, `vec`
    pub path: Vec<Ident>,
    /// `#function`: the enclosing declaration's name as Swift spells it (`greet(name:)`), `None`
    /// at top level
    pub function: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Arg {
    pub label: Option<Ident>,
    pub value: Expr,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Closure {
    pub captures: Vec<Capture>,
    /// `None` when the closure has no `in` signature (may use `$0`)
    pub params: Option<Vec<ClosureParam>>,
    pub effects: Effects,
    pub ret: Option<Type>,
    pub body: Block,
    /// `\Root.a.b`: the closure is a key path literal (its body is the path applied to `$0`,
    /// or to the typed parameter). It is that closure where a function is expected (SE-0249),
    /// and a `KeyPath` value elsewhere.
    pub key_path: Option<Box<KeyPathExpr>>,
    /// `{ @MainActor in … }`: the global actor the closure is isolated to
    pub global_actor: Option<Ident>,
    /// `{ @Sendable in … }` (the closure's inferred type is unchanged; region isolation takes
    /// the value to be Sendable)
    pub sendable: bool,
}

/// A key path literal, `\Person.address?.city` or `\.[0]`.
#[derive(Clone, Debug)]
pub struct KeyPathExpr {
    /// the written root type (`\Person.name`); `None` for `\.name`
    pub root: Option<Type>,
    pub components: Vec<KeyPathComponent>,
    /// written as an argument of a call (`xs.map(\.name)`): a function there, unless the
    /// parameter is a key path type
    pub call_arg: bool,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum KeyPathComponent {
    /// `.name`, `.0`
    Member(Ident),
    /// `.self`
    SelfRef(Span),
    /// `[args]`
    Subscript(Vec<Arg>, Span),
    /// `?` (optional chaining)
    Optional(Span),
    /// `!`
    Force(Span),
}

/// One entry of a closure's capture list: `[x]`, `[weak self]`, `[unowned obj]`.
#[derive(Clone, Debug)]
pub struct Capture {
    pub ownership: Option<RefOwnership>,
    pub name: Ident,
}

#[derive(Clone, Debug)]
pub struct ClosureParam {
    /// `None` for `_`
    pub name: Option<Ident>,
    pub mode: ParamMode,
    pub ty: Option<Type>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct IfExpr {
    pub conds: Vec<Condition>,
    pub then_block: Block,
    pub else_branch: Option<ElseBranch>,
}

#[derive(Clone, Debug)]
pub enum ElseBranch {
    If(Box<Expr>),
    Block(Block),
}

#[derive(Clone, Debug)]
pub struct SwitchExpr {
    pub subject: Expr,
    pub cases: Vec<SwitchCase>,
}

#[derive(Clone, Debug)]
pub struct SwitchCase {
    /// empty = `default:`
    pub items: Vec<CaseItem>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct CaseItem {
    pub pattern: Pattern,
    pub where_clause: Option<Expr>,
}

// ───────────────────────────────────────────────────────────── patterns

#[derive(Clone, Debug)]
pub struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum PatternKind {
    /// `_`
    Wildcard,
    /// identifier: a binding when under `let`/`var` (or in irrefutable position),
    /// otherwise a reference to an existing value (lowering decides)
    Ident(Ident),
    /// `let p` / `var p` – marks bindings inside `p` (`is_let == false` → mutable)
    Binding { is_let: bool, inner: Box<Pattern> },
    /// `(a, b)`
    Tuple(Vec<Pattern>),
    /// `.circle(let r)` / `Shape.circle(radius: let r)` / `.none`
    EnumCase { ty: Option<Vec<PathSegment>>, case: Ident, payload: Option<Vec<PatternArg>> },
    /// literal: Int/Float/Str/Char/Bool/Nil, possibly negated
    Literal(Expr),
    /// `1...5`, `0..<10`
    Range { lo: Option<Expr>, hi: Option<Expr>, closed: bool },
    /// `x?` – `.some(x)` sugar
    OptionalSome(Box<Pattern>),
    /// type-annotated pattern in irrefutable position: `let (a, b): (Int, Int)`
    Typed(Box<Pattern>, Type),
    /// `is T`
    Is(Type),
    /// `let e as T` (a downcast; only in `catch`)
    Cast(Box<Pattern>, Type),
}

#[derive(Clone, Debug)]
pub struct PatternArg {
    pub label: Option<Ident>,
    pub pattern: Pattern,
}
