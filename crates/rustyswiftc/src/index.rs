//! Crate-wide declaration index: a pre-pass over the rustyswift AST that records what the
//! lowering needs but cannot see locally (labels → mangled names, struct fields, enum
//! cases, which functions throw, parameter conventions). It is a symbol table keyed by
//! names visible in the syntax, not type inference.
#![allow(dead_code)] // some recorded facts are only used by later lowering passes

use crate::fx::{HashMap, HashSet};

use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

/// `f(a:b:)` → `f__a_b`; unlabeled params contribute "" (`insert(_:at:)` → `insert___at`);
/// all-unlabeled (or no params) keeps the base name.
/// The method names of the std traits that every value has or that the lowering calls with
/// method syntax (`Clone`, `ToString`, `PartialEq`, `Ord`, `Hash`, `Display`, `Into`, `Drop`,
/// `Deref`, `Borrow`, `AsRef`, `Any`): a program's method of one of these names, without argument
/// labels, is lowered as `ts_<name>`, so that it neither shadows the trait's method in the
/// lowering's own calls (an inherent `clone()` would be called for each implicit copy) nor is
/// ambiguous with it.
pub const RESERVED_METHOD_NAMES: &[&str] = &[
    "drop", "clone", "clone_from", "to_owned", "to_string", "eq", "ne", "cmp", "partial_cmp", "lt", "le", "gt", "ge", "hash", "fmt", "into",
    "try_into", "deref", "deref_mut", "borrow", "borrow_mut", "as_ref", "as_mut", "type_id",
];

pub fn mangle(base: &str, labels: &[Option<String>]) -> String {
    if labels.iter().all(|l| l.is_none()) {
        // `func drop(_:)` would be shadowed by `Drop::drop` on a class reference (`Rc<C>`) (#257),
        // and a method named like a std trait's that the lowering calls (`x.clone()` for a
        // copy, `a.eq(&b)`) would shadow it, or be ambiguous with it on a class reference
        if RESERVED_METHOD_NAMES.contains(&base) {
            return format!("ts_{base}");
        }
        return base.to_string();
    }
    let parts: Vec<&str> = labels.iter().map(|l| l.as_deref().unwrap_or("")).collect();
    format!("{base}__{}", parts.join("_"))
}

/// The Rust name of an initializer: `init` and its labels, or its overload name (#326).
pub fn init_mangled(i: &InitDecl) -> String {
    mangle(i.rust_base.as_deref().unwrap_or("init"), &param_labels(&i.params))
}

/// Builtin types an enum can take raw values of (`enum E: Int`).
pub const RAW_TYPES: &[&str] = &["Int", "Int8", "Int16", "Int32", "Int64", "UInt", "UInt8", "UInt16", "UInt32", "UInt64", "String", "Character", "Double", "Float"];

pub fn param_labels(params: &[Param]) -> Vec<Option<String>> {
    params.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect()
}

#[derive(Clone, Debug)]
pub struct FuncInfo {
    pub base: String,
    pub mangled: String,
    pub labels: Vec<Option<String>>,
    pub params: Vec<Param>,
    pub is_static: bool,
    pub throws: bool,
    pub modes: Vec<ParamMode>,
    pub param_types: Vec<Type>,
    pub ret: Option<Type>,
    /// labels of parameters that have default values, with their position
    pub defaults: Vec<bool>,
    /// `init?`
    pub failable: bool,
    /// the function's own generic parameter names
    pub generics: Vec<String>,
    /// the protocols each of those parameters is constrained to (inline and in the `where`
    /// clause), by name
    pub generic_bounds: Vec<(String, Vec<String>)>,
    /// `mutating func`
    pub mutating: bool,
    /// `rethrows`: a call without `try` is unwrapped (its closure arguments do not throw)
    pub rethrows: bool,
    /// `throws(E)`: the thrown error type (#131)
    pub throws_ty: Option<Type>,
    /// `async func`: a call is awaited (`.await`) only when this is set
    pub is_async: bool,
    /// the type or protocol whose declaration or extension declares the method (empty for a
    /// free function)
    pub owner: String,
}

#[derive(Clone, Debug, Default)]
pub struct StructInfo {
    pub fields: Vec<(String, Option<Type>)>,
    /// stored-property default values (`var x = 0`)
    pub field_defaults: HashMap<String, Expr>,
    /// mangled names of explicit `init`s
    pub inits: Vec<String>,
    pub generic_params: Vec<String>,
    /// the protocols each generic parameter is constrained to (see `FuncInfo.generic_bounds`)
    pub generic_bounds: Vec<(String, Vec<String>)>,
    /// an `init` is declared in the struct's body (otherwise only in extensions, which keep
    /// the memberwise initializer, as in Swift)
    pub body_init: bool,
    /// the stored properties declared with `let` (a key path to one is read-only)
    pub let_fields: Vec<String>,
}

/// How a class's stored property is stored (`docs/design/classes.md`, "Stored properties").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    /// `let p: T` → a plain field
    Let,
    /// `var p: T` → `::rustyswift_rt::Field<T>`
    Var,
    /// `weak var p: C?` → `::rustyswift_rt::Field<::rustyswift_rt::WeakRef<C>>`
    Weak,
    /// `unowned let p: C` → `::rustyswift_rt::Unowned<C>`
    UnownedLet,
    /// `unowned var p: C` → `::rustyswift_rt::Field<::rustyswift_rt::Unowned<C>>`
    UnownedVar,
}

#[derive(Clone, Debug)]
pub struct ClassProp {
    pub name: String,
    pub kind: PropKind,
    pub ty: Option<Type>,
    pub default: Option<Expr>,
    pub span: Span,
}

#[derive(Clone, Debug, Default)]
pub struct ClassInfo {
    /// stored properties, in declaration order
    pub props: Vec<ClassProp>,
    pub has_deinit: bool,
    /// mangled names of `convenience init`s
    pub convenience: HashSet<String>,
    /// the synthesized `init()` (every stored property has a default)
    pub default_init: bool,
    /// the class's own generic parameter names
    pub generic_params: Vec<String>,
    /// `final class`
    pub is_final: bool,
    /// `actor A` (lowered as a class)
    pub is_actor: bool,
    /// `class C: @unchecked Sendable`
    pub unchecked_sendable: bool,
    /// the stored properties declared `nonisolated(unsafe)`
    pub unsafe_props: HashSet<String>,
}

impl ClassInfo {
    pub fn prop(&self, name: &str) -> Option<&ClassProp> {
        self.props.iter().find(|p| p.name == name)
    }
}

#[derive(Clone, Debug)]
pub struct CaseInfo {
    pub enum_name: String,
    /// `None` → no payload; `Some(labels)` per payload element
    pub payload: Option<Vec<Option<String>>>,
    /// declared payload types, parallel to `payload` (`None` where it mentions the enum's
    /// generic parameters)
    pub payload_types: Vec<Option<Type>>,
    /// the declared payload types as written, generic parameters included: meaningful inside the
    /// enum's own declaration, where its generic parameters are in scope (#182)
    pub declared_payload_types: Vec<Type>,
    pub indirect: bool,
    /// per payload: stored behind a pointer (an `indirect` payload that could contain the enum)
    pub boxed: Vec<bool>,
    /// the pointer is an `Rc` (shared on copy, so copying the enum is cheap) rather than a `Box`;
    /// `Box` for an enum that cannot be copied (an `any P` payload)
    pub rc: bool,
}

impl CaseInfo {
    /// Is payload `i` stored behind a pointer?
    pub fn is_boxed(&self, i: usize) -> bool {
        self.boxed.get(i).copied().unwrap_or(false)
    }
    /// The pointer of boxed payloads: `Rc` or `Box`.
    pub fn pointer(&self) -> &'static [&'static str] {
        if self.rc { &["std", "rc", "Rc"] } else { &["std", "boxed", "Box"] }
    }
    pub fn is_struct_variant(&self) -> bool {
        matches!(&self.payload, Some(ls) if !ls.is_empty() && ls.iter().all(|l| l.is_some()))
    }
}

#[derive(Clone, Debug, Default)]
pub struct ProtocolInfo {
    /// mangled method names (requirements and default impls)
    pub methods: HashSet<String>,
    /// property requirements (`var x: T { get }`) → lowered as methods
    pub properties: HashSet<String>,
    /// property requirements declared `{ get set }`
    pub settable: HashSet<String>,
    pub assoc_types: HashSet<String>,
    /// primary associated types, in order (`protocol P<Element>`)
    pub primary: Vec<String>,
    /// methods and properties declared only in a protocol extension (not requirements): Swift
    /// dispatches them statically, so a conforming type's member of the same name does not
    /// replace them (#104)
    pub ext_only: HashSet<String>,
    /// associated types the protocol's `where` clause fixes (`BinaryInteger`'s
    /// `where Stride == Int`): name → type (`Self` for the conforming type)
    pub same_types: HashMap<String, Type>,
    /// whether it has a subscript requirement (its trait then refines the runtime's
    /// `SubscriptGet`, whose associated `Value` a projection `Self::Value` would also name)
    pub has_subscript: bool,
    /// operator requirements whose left operand is another type than `Self`
    /// (`static func * (lhs: Double, rhs: Self) -> Self`): operator → that operand's type
    pub lhs_ops: Vec<(String, Type)>,
    /// whether it has an operator requirement, whose Rust operator supertrait (`Add`, the
    /// runtime's `TsLMul`) has an associated `Output`
    pub has_operator: bool,
}

impl ProtocolInfo {
    /// Whether a conforming type's member with this key implements the protocol (goes into its
    /// `impl P for T`): a requirement, not an extension-only method.
    pub fn is_witness(&self, key: &str) -> bool {
        (self.methods.contains(key) || self.properties.contains(key)) && !self.ext_only.contains(key)
    }
}

/// What an unqualified name inside a type's body can refer to (Swift's implicit `self`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberKind {
    Field,
    Computed,
    Method,
    StaticMethod,
    StaticVar,
}

#[derive(Default, Debug)]
pub struct Index {
    /// the types an extension declares `@unchecked Sendable` (`extension C: @unchecked Sendable`)
    pub unchecked_extensions: HashSet<String>,
    /// type (or protocol) name → member base name → kind
    pub type_members: HashMap<String, HashMap<String, MemberKind>>,
    /// free functions by mangled name
    pub funcs: HashMap<String, FuncInfo>,
    /// methods by mangled name (across all types)
    pub methods: HashMap<String, Vec<FuncInfo>>,
    /// free functions by base name
    pub funcs_by_base: HashMap<String, Vec<FuncInfo>>,
    /// methods (and inits, base "init") by base name, with owner type
    pub methods_by_base: HashMap<String, Vec<(String, FuncInfo)>>,
    /// `methods_by_base[base]`'s positions by owner, built on first use (the index doesn't change
    /// once built): a common name (`init`, `describe`) has an entry for most types of a large
    /// module, and filtering all of them for each lookup was quadratic
    methods_by_owner: std::cell::OnceCell<HashMap<String, HashMap<String, Vec<usize>>>>,
    pub structs: HashMap<String, StructInfo>,
    /// enum name → case name → info
    pub enums: HashMap<String, Vec<(String, CaseInfo)>>,
    /// case name → enums declaring it
    pub cases_by_name: HashMap<String, Vec<String>>,
    pub protocols: HashMap<String, ProtocolInfo>,
    /// every stored field name of every struct
    pub stored_fields: HashSet<String>,
    /// computed property names (structs, enums, extensions, protocols)
    pub computed: HashSet<String>,
    /// `(owner, name)` of each computed property (and protocol property requirement)
    pub computed_on: HashSet<(String, String)>,
    /// `(type, name)` of static stored properties whose initializer is not a Rust constant
    /// expression (`static let names = ["a"]`): lowered to an associated function `names()`
    pub lazy_statics: HashSet<(String, String)>,
    /// stored statics and their initializers, classified once the whole file is indexed
    static_inits: Vec<(String, String, Expr)>,
    /// struct / enum / protocol / typealias names declared in the crate
    pub types: HashSet<String>,
    pub typealiases: HashSet<String>,
    /// explicit initializers per type
    pub inits: HashMap<String, Vec<FuncInfo>>,
    /// type (or protocol) name → property name → declared type (stored, computed, static)
    pub member_types: HashMap<String, HashMap<String, Type>>,
    /// type name → `typealias` declared in it (`typealias Element = Int`) → target
    pub member_aliases: HashMap<String, HashMap<String, Type>>,
    /// type name → protocols it conforms to (declaration and extensions); protocol → inherited protocols
    pub conformances: HashMap<String, Vec<String>>,
    /// non-generic `typealias A = T` → T
    pub alias_targets: HashMap<String, Type>,
    /// generic `typealias A<T, U> = …` → (`[T, U]`, target)
    pub generic_aliases: HashMap<String, (Vec<String>, Type)>,
    /// generic enum name → its generic parameters (`enum E<T>` → `[T]`)
    pub enum_generics: HashMap<String, Vec<String>>,
    /// superclasses, subclasses and class kinds (`inherit.rs`)
    pub hierarchy: crate::inherit::Hierarchy,
    /// type name → its `subscript` declarations
    pub subscripts: HashMap<String, Vec<SubscriptInfo>>,
    /// the `@dynamicMemberLookup` types: `x.name`, for a member `name` they lack, is
    /// `x[dynamicMember: "name"]` or `x[dynamicMember: \Root.name]` (`lower/expr.rs`)
    pub dyn_member_types: HashSet<String>,
    /// type name → properties assigned through `ts_set_<name>` (computed setters, observed stored properties)
    pub setters: HashMap<String, HashSet<String>>,
    /// (type, name) of the `static` computed properties with a setter (`T.s = v` calls
    /// `T::ts_set_s(v)`)
    pub static_setters: HashSet<(String, String)>,
    /// every property name in `setters`
    pub setter_names: HashSet<String>,
    /// classes (also recorded in `structs`, for member lookup)
    pub classes: HashMap<String, ClassInfo>,
    /// class-constrained protocols (`protocol P: AnyObject`, or inheriting one)
    pub class_protocols: HashSet<String>,
    /// types declared by imported rustyswift libraries (indexed from their interfaces, not lowered)
    pub external: HashSet<String>,
    /// names imported one by one from crates (`import serde_json.from_str` → `from_str`)
    pub imported_items: HashSet<String>,
    /// std modules brought in by `import std.fs`, `import std.sync.mpsc`: the module's own name
    /// and its path (`fs` → `std.fs`), so that `fs.read_to_string(p)` names it (#427)
    pub imported_modules: HashMap<String, Vec<String>>,
    /// the public free functions of the standard library's RustySwift part (`rustyswift_core`),
    /// by base name, from its interface (`librustyswift_core.rustyswiftmodule`): a call that no
    /// declaration of the program matches resolves against them, so their parameters' labels,
    /// conventions and types apply as to the program's own functions
    pub core_funcs: HashMap<String, Vec<FuncInfo>>,
    /// the mangled names of the standard library's `@_arrayLike extension Sequence` members
    /// (`contains(_:)`): not members of a Set, Dictionary or String, which keep their own
    pub array_like_members: HashSet<String>,
    /// `(text type, member)` of the instance members of the program's `extension String`,
    /// `extension Substring` and `extension StringProtocol` (as written: the latter two are
    /// `extension String`s by the time the index sees them, `main.rs`), by mangled name
    pub text_ext_members: HashSet<(String, String)>,
    /// the standard library's RustySwift part, indexed from its interface: its protocols'
    /// requirements (`BinaryInteger`'s `var magnitude: Magnitude`) type a generic parameter's
    /// members (`x.magnitude` for `x: T`, `T: BinaryInteger`, is a `T.Magnitude`)
    pub core: Option<std::rc::Rc<Index>>,
}

#[derive(Clone, Debug)]
pub struct SubscriptInfo {
    pub params: Vec<Param>,
    pub ret: Type,
    pub settable: bool,
    /// position among the type's subscripts (names the lowered accessors)
    pub index: usize,
    pub kw_span: Span,
    /// the subscript's own generic parameters (`subscript<T>(…)`): called through its accessor
    /// methods, not the runtime traits (#235)
    pub generics: Vec<String>,
    /// called through its accessor methods, not the runtime traits: a generic subscript, or one
    /// whose index types an earlier subscript of the type already has (`subscript(row r: Int)`
    /// beside `subscript(i: Int)`, which would be a second `SubscriptGet<i64>` impl, #357)
    pub direct: bool,
}

impl Index {
    /// Does a protocol `owner` conforms to (directly or through inheritance) require a property
    /// `name`? A `static let` of that name is then its witness.
    fn static_requirement(&self, owner: &str, name: &str) -> bool {
        let mut seen: HashSet<&str> = HashSet::default();
        let mut work: Vec<&str> = self.conformances.get(owner).map(|v| v.iter().map(String::as_str).collect()).unwrap_or_default();
        while let Some(p) = work.pop() {
            if !seen.insert(p) {
                continue;
            }
            if self.protocols.get(p).is_some_and(|i| i.properties.contains(name) && !i.ext_only.contains(name)) {
                return true;
            }
            work.extend(self.conformances.get(p).into_iter().flatten().map(String::as_str));
        }
        false
    }

    /// Is `name` a struct, enum or protocol declared in this crate (not an imported module's)?
    pub fn is_local_type(&self, name: &str) -> bool {
        !self.external.contains(name) && (self.structs.contains_key(name) || self.enums.contains_key(name) || self.protocols.contains_key(name))
    }

    pub fn build(file: &File) -> Index {
        let mut ix = Index::default();
        for item in &file.items {
            ix.item(item, None);
        }
        ix.hierarchy = crate::inherit::Hierarchy::build(&file.items);
        for n in &ix.unchecked_extensions {
            if let Some(c) = ix.classes.get_mut(n) {
                c.unchecked_sendable = true;
            }
        }
        // a static needs lazy initialization unless its initializer is a Rust `const` (this
        // needs every type's initializers, so it runs after indexing, #174)
        // (a witness of a protocol's static property requirement is a function too: the
        // requirement is `fn sides() -> i64` in the protocol's trait)
        for (owner, name, init) in std::mem::take(&mut ix.static_inits) {
            if !ix.static_is_const(&init, &owner) || ix.static_requirement(&owner, &name) {
                ix.lazy_statics.insert((owner, name));
            }
        }
        // subscripts reached through their accessors (#235, #357)
        for subs in ix.subscripts.values_mut() {
            let keys: Vec<Option<Vec<String>>> =
                subs.iter().map(|s| s.generics.is_empty().then(|| s.params.iter().map(|p| crate::overloads::type_text(&p.ty)).collect())).collect();
            for (j, s) in subs.iter_mut().enumerate() {
                s.direct = keys[j].is_none() || keys[..j].contains(&keys[j]);
            }
        }
        // a protocol inheriting a class-constrained protocol is class-constrained too
        loop {
            let more: Vec<String> = ix
                .protocols
                .keys()
                .filter(|p| !ix.class_protocols.contains(*p) && ix.conformances.get(*p).is_some_and(|i| i.iter().any(|q| ix.class_protocols.contains(q))))
                .cloned()
                .collect();
            if more.is_empty() {
                break;
            }
            ix.class_protocols.extend(more);
        }
        ix
    }

    fn func_info(base: &str, f_params: &[Param], effects: &Effects, ret: Option<&Type>, is_static: bool) -> FuncInfo {
        let labels = param_labels(f_params);
        FuncInfo {
            base: base.to_string(),
            mangled: mangle(base, &labels),
            labels,
            params: f_params.to_vec(),
            is_static,
            throws: effects.throws.is_some(),
            modes: f_params.iter().map(|p| p.mode).collect(),
            param_types: f_params.iter().map(|p| p.ty.clone()).collect(),
            ret: ret.cloned(),
            defaults: f_params.iter().map(|p| p.default.is_some()).collect(),
            failable: false,
            generics: vec![],
            generic_bounds: vec![],
            mutating: false,
            rethrows: effects.rethrows,
            throws_ty: effects.throws.clone().flatten().map(|t| *t),
            is_async: effects.is_async,
            owner: String::new(),
        }
    }

    fn member(&mut self, owner: Option<&str>, name: &str, kind: MemberKind) {
        if let Some(o) = owner {
            self.type_members.entry(o.to_string()).or_default().entry(name.to_string()).or_insert(kind);
        }
    }

    /// Can a static's initializer be a Rust associated `const`? Numeric and Boolean literals, and
    /// calls of crate types (`Self(x: 1)`) with such arguments. Anything else (a `String`, an
    /// Array, a function call) is lowered to an associated function instead.
    pub fn static_is_const(&self, e: &Expr, owner: &str) -> bool {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => true,
            ExprKind::Unary(_, x) | ExprKind::Paren(x) => self.static_is_const(x, owner),
            ExprKind::Call(c, args) => {
                let ty = match &c.kind {
                    ExprKind::SelfType => owner,
                    ExprKind::Ident(id, _) if self.types.contains(&id.name) => id.name.as_str(),
                    _ => return false,
                };
                // a struct's memberwise initializer is a struct literal; a user-written `init`
                // (`init(rawValue:)`) is a function call
                let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
                self.structs.contains_key(ty)
                    && !self.classes.contains_key(ty)
                    && !self.inits.get(ty).is_some_and(|fs| fs.iter().any(|f| f.labels == labels))
                    && args.iter().all(|a| self.static_is_const(&a.value, owner))
            }
            _ => false,
        }
    }

    fn item(&mut self, item: &Item, owner: Option<&str>) {
        if item.attrs.iter().any(|a| a.path.len() == 1 && a.name.name == "dynamicMemberLookup")
            && let ItemKind::Struct(StructDecl { name, .. }) | ItemKind::Class(StructDecl { name, .. }) | ItemKind::Enum(EnumDecl { name, .. }) = &item.kind
        {
            self.dyn_member_types.insert(name.name.clone());
        }
        match &item.kind {
            ItemKind::Func(f) if owner.is_some() => {
                let k = if item.mods.is_static { MemberKind::StaticMethod } else { MemberKind::Method };
                self.member(owner, &f.name.name, k);
            }
            ItemKind::Var(v) if owner.is_some() => {
                for (n, ty) in stored_names(&v.pattern, v.ty.as_ref()) {
                    if let (Some(o), Some(t)) = (owner, ty.or_else(|| v.init.as_ref().and_then(swift_literal_type))) {
                        self.member_types.entry(o.to_string()).or_default().entry(n.clone()).or_insert(t);
                    }
                    if item.mods.is_static && v.getter.is_none()
                        && let Some(e) = &v.init
                    {
                        self.static_inits.push((owner.unwrap_or("").to_string(), n.clone(), e.clone()));
                    }
                    let k = match (item.mods.is_static, v.getter.is_some() || v.init.is_none() && owner.is_some_and(|o| self.protocols.contains_key(o))) {
                        (true, _) => MemberKind::StaticVar,
                        (false, true) => MemberKind::Computed,
                        (false, false) => MemberKind::Field,
                    };
                    self.member(owner, &n, k);
                }
            }
            _ => {}
        }
        match &item.kind {
            ItemKind::Func(f) => {
                let mut info = Self::func_info(&f.name.name, &f.params, &f.effects, f.ret.as_ref(), item.mods.is_static);
                info.mutating = item.mods.is_mutating;
                info.generics = f.generics.params.iter().map(|p| p.name.name.clone()).collect();
                info.generic_bounds = generic_bounds(&f.generics);
                let name = info.mangled.clone();
                match owner {
                    None => {
                        self.funcs_by_base.entry(info.base.clone()).or_default().push(info.clone());
                        self.funcs.insert(name, info);
                    }
                    Some(o) => {
                        info.owner = o.to_string();
                        self.methods_by_base.entry(info.base.clone()).or_default().push((o.to_string(), info.clone()));
                        self.methods.entry(name).or_default().push(info);
                    }
                }
            }
            ItemKind::Init(init) => {
                let mut info = Self::func_info("init", &init.params, &init.effects, None, true);
                info.mangled = init_mangled(init);
                info.failable = init.failable;
                info.generics = init.generics.params.iter().map(|p| p.name.name.clone()).collect();
                info.generic_bounds = generic_bounds(&init.generics);
                let name = info.mangled.clone();
                if let Some(owner) = owner {
                    if let Some(s) = self.structs.get_mut(owner) {
                        s.inits.push(name.clone());
                    }
                    self.inits.entry(owner.to_string()).or_default().push(info.clone());
                    self.methods_by_base.entry("init".into()).or_default().push((owner.to_string(), info.clone()));
                }
                self.methods.entry(name).or_default().push(info);
            }
            ItemKind::Var(v) => {
                if let (Some(o), PatternKind::Ident(id)) = (owner, &v.pattern.kind)
                    && (v.setter.is_some() || v.will_set.is_some() || v.did_set.is_some())
                {
                    if item.mods.is_static {
                        self.static_setters.insert((o.to_string(), id.name.clone()));
                    }
                    self.setters.entry(o.to_string()).or_default().insert(id.name.clone());
                    self.setter_names.insert(id.name.clone());
                }
                if owner.is_some()
                    && (v.getter.is_some() || (v.init.is_none() && v.ty.is_some() && self.protocols.contains_key(owner.unwrap_or(""))))
                        && let PatternKind::Ident(id) = &v.pattern.kind {
                            self.computed.insert(id.name.clone());
                            self.computed_on.insert((owner.unwrap_or_default().to_string(), id.name.clone()));
                        }
            }
            ItemKind::Class(s) => {
                let name = s.name.name.clone();
                let mut info = ClassInfo {
                    generic_params: s.generics.params.iter().map(|p| p.name.name.clone()).collect(),
                    is_final: item.mods.is_final,
                    is_actor: item.mods.is_actor,
                    unchecked_sendable: item.mods.unchecked_sendable.is_some(),
                    ..ClassInfo::default()
                };
                for m in &s.members {
                    match &m.kind {
                        ItemKind::Var(v) if v.getter.is_none() && !m.mods.is_static => {
                            for (n, ty) in stored_names(&v.pattern, v.ty.as_ref()) {
                                let kind = match (m.mods.ownership, v.is_let) {
                                    (Some(RefOwnership::Weak), _) => PropKind::Weak,
                                    (Some(_), true) => PropKind::UnownedLet,
                                    (Some(_), false) => PropKind::UnownedVar,
                                    (None, true) => PropKind::Let,
                                    (None, false) => PropKind::Var,
                                };
                                let ty = ty.or_else(|| v.init.as_ref().and_then(|e| swift_literal_type(e).or_else(|| constructed_type(e))));
                                if m.mods.nonisolated_unsafe {
                                    info.unsafe_props.insert(n.clone());
                                }
                                info.props.push(ClassProp { name: n, kind, ty, default: v.init.clone(), span: m.span });
                            }
                        }
                        ItemKind::Deinit(_) => info.has_deinit = true,
                        ItemKind::Init(i) if m.mods.is_convenience => {
                            info.convenience.insert(init_mangled(i));
                        }
                        _ => {}
                    }
                }
                let has_init = s.members.iter().any(|m| matches!(m.kind, ItemKind::Init(_))) || item.attrs.iter().any(|a| a.path.len() == 1 && a.name.name == crate::member_where::BODY_INIT_ATTR);
                // `init()` is synthesized when every stored property has a default (an optional
                // `var` defaults to `nil`)
                info.default_init = !has_init
                    && info.props.iter().all(|p| p.default.is_some() || p.kind == PropKind::Weak || (p.kind == PropKind::Var && p.ty.as_ref().is_some_and(|t| matches!(t.kind, TypeKind::Optional(_)))));
                let as_struct = StructDecl { name: s.name.clone(), generics: s.generics.clone(), inherits: s.inherits.clone(), members: s.members.clone() };
                self.item(&Item { kind: ItemKind::Struct(as_struct), ..item.clone() }, owner);
                for p in &info.props {
                    if let Some(t) = &p.ty {
                        self.member_types.entry(name.clone()).or_default().entry(p.name.clone()).or_insert_with(|| t.clone());
                    }
                }
                if info.default_init {
                    let mut f = Self::func_info("init", &[], &Effects::default(), None, true);
                    f.mangled = "init".into();
                    if let Some(si) = self.structs.get_mut(&name) {
                        si.inits.push("init".into());
                    }
                    self.inits.entry(name.clone()).or_default().push(f.clone());
                    self.methods_by_base.entry("init".into()).or_default().push((name.clone(), f.clone()));
                    self.methods.entry("init".into()).or_default().push(f);
                }
                self.classes.insert(name, info);
            }
            ItemKind::Struct(s) => {
                let name = s.name.name.clone();
                self.types.insert(name.clone());
                self.conforms(&name, &s.inherits);
                let mut info = StructInfo {
                    generic_params: s.generics.params.iter().map(|p| p.name.name.clone()).collect(),
                    generic_bounds: generic_bounds(&s.generics),
                    body_init: s.members.iter().any(|m| matches!(m.kind, ItemKind::Init(_))) || item.attrs.iter().any(|a| a.path.len() == 1 && a.name.name == crate::member_where::BODY_INIT_ATTR),
                    ..Default::default()
                };
                for m in &s.members {
                    if let ItemKind::Var(v) = &m.kind
                        && v.getter.is_none() && !m.mods.is_static {
                            let names = stored_names(&v.pattern, v.ty.as_ref());
                            if let (Some(init), [(n, _)]) = (&v.init, names.as_slice()) {
                                info.field_defaults.insert(n.clone(), init.clone());
                            }
                            // `var next: Node?` starts as `nil`, so the memberwise initializer
                            // may leave it out (Swift's implicit default)
                            if !v.is_let
                                && v.init.is_none()
                                && let [(n, Some(Type { kind: TypeKind::Optional(_), .. }))] = names.as_slice()
                            {
                                info.field_defaults.insert(n.clone(), Expr { kind: ExprKind::Nil, span: m.span });
                            }
                            for (n, ty) in names {
                                self.stored_fields.insert(n.clone());
                                if v.is_let {
                                    info.let_fields.push(n.clone());
                                }
                                info.fields.push((n, ty));
                            }
                        }
                }
                self.structs.insert(name.clone(), info);
                for m in &s.members {
                    self.item(m, Some(&name));
                }
            }
            ItemKind::Enum(e) => {
                let name = e.name.name.clone();
                self.types.insert(name.clone());
                self.conforms(&name, &e.inherits);
                // `CaseIterable`'s synthesized `allCases`, named bare in the type's own members
                if e.inherits.iter().any(|t| type_head_name(t).as_deref() == Some("CaseIterable")) {
                    self.member(Some(&name), "allCases", MemberKind::StaticVar);
                }
                let generics: Vec<String> = e.generics.params.iter().map(|p| p.name.name.clone()).collect();
                let mut cases = vec![];
                let rc = indirect_rc(e);
                for c in &e.cases {
                    let indirect = c.indirect || item.mods.is_indirect;
                    let info = CaseInfo {
                        enum_name: name.clone(),
                        payload: c.payload.as_ref().map(|ps| ps.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect()),
                        payload_types: c
                            .payload
                            .as_ref()
                            .map(|ps| ps.iter().map(|p| (!mentions_any(&p.ty, &generics)).then(|| p.ty.clone())).collect())
                            .unwrap_or_default(),
                        declared_payload_types: c.payload.as_ref().map(|ps| ps.iter().map(|p| p.ty.clone()).collect()).unwrap_or_default(),
                        indirect,
                        boxed: c.payload.as_ref().map(|ps| ps.iter().map(|p| indirect && needs_box(&p.ty)).collect()).unwrap_or_default(),
                        rc,
                    };
                    self.cases_by_name.entry(c.name.name.clone()).or_default().push(name.clone());
                    cases.push((c.name.name.clone(), info));
                }
                if !generics.is_empty() {
                    self.enum_generics.insert(name.clone(), generics.clone());
                }
                self.enums.insert(name.clone(), cases);
                // `enum E: Int` (a raw-value type): the synthesized failable `init(rawValue:)`
                if let Some(raw) = e.inherits.first()
                    && let TypeKind::Path(segs) = &raw.kind
                    && segs.len() == 1
                    && RAW_TYPES.contains(&segs[0].name.name.as_str())
                {
                    let label = Ident { name: "rawValue".into(), span: raw.span };
                    let p = Param { label: Some(label.clone()), name: Some(label), mode: ParamMode::Owned, ty: raw.clone(), default: None, variadic: false, escaping: false, autoclosure: false, builder: None, isolated: false, sending: false, span: raw.span };
                    let mut info = Self::func_info("init", &[p], &Effects::default(), Some(&named_type(&name)), true);
                    info.failable = true;
                    self.inits.entry(name.clone()).or_default().push(info.clone());
                    self.methods_by_base.entry("init".into()).or_default().push((name.clone(), info));
                    // the synthesized `rawValue` property, so a bare `rawValue` in a member is `self.rawValue` (#140)
                    self.member(Some(&name), "rawValue", MemberKind::Computed);
                    // (typed: `S.a.rawValue.uppercased()`, `$0.rawValue` in a closure)
                    self.member_types.entry(name.clone()).or_default().entry("rawValue".into()).or_insert_with(|| raw.clone());
                }
                for m in &e.members {
                    self.item(m, Some(&name));
                }
            }
            ItemKind::Protocol(p) => {
                let name = p.name.name.clone();
                self.types.insert(name.clone());
                if p.inherits.iter().any(|t| matches!(type_head_name(t).as_deref(), Some("AnyObject" | "class"))) {
                    self.class_protocols.insert(name.clone());
                }
                self.conforms(&name, &p.inherits);
                let mut info = ProtocolInfo { primary: p.primary.iter().map(|i| i.name.clone()).collect(), ..Default::default() };
                for r in &p.where_clause {
                    if let Requirement::SameType(a, t) = r
                        && let TypeKind::Path(segs) = &a.kind
                        && let Some(last) = segs.last()
                        && (segs.len() == 1 || (segs.len() == 2 && segs[0].name.name == "Self"))
                    {
                        info.same_types.insert(last.name.name.clone(), t.clone());
                    }
                }
                for m in &p.members {
                    match &m.kind {
                        ItemKind::Func(f) => {
                            info.methods.insert(mangle(&f.name.name, &param_labels(&f.params)));
                            let is_self = |t: &Type| matches!(t.kind, TypeKind::SelfType) || matches!(&t.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "Self");
                            if m.mods.is_static && f.body.is_none() && f.name.name.chars().all(|c| "+-*/%&|^<>=!~".contains(c)) {
                                info.has_operator = true;
                            }
                            if m.mods.is_static
                                && f.ret.as_ref().is_some_and(is_self)
                                && f.body.is_none()
                                && matches!(f.name.name.as_str(), "+" | "-" | "*" | "/" | "%")
                                && let [a, b] = f.params.as_slice()
                                && !is_self(&a.ty)
                                && is_self(&b.ty)
                            {
                                info.lhs_ops.push((f.name.name.clone(), a.ty.clone()));
                            }
                        }
                        ItemKind::Init(i) => {
                            info.methods.insert(mangle("init", &param_labels(&i.params)));
                        }
                        ItemKind::Var(v) => {
                            if let PatternKind::Ident(id) = &v.pattern.kind {
                                info.properties.insert(id.name.clone());
                                if v.settable && !m.mods.is_static {
                                    info.settable.insert(id.name.clone());
                                    // assigned through `ts_set_<name>` on a generic or `Self`
                                    self.setters.entry(name.clone()).or_default().insert(id.name.clone());
                                    self.setter_names.insert(id.name.clone());
                                }
                                self.computed.insert(id.name.clone());
                                self.computed_on.insert((name.clone(), id.name.clone()));
                            }
                        }
                        ItemKind::AssociatedType(a) => {
                            info.assoc_types.insert(a.name.name.clone());
                        }
                        ItemKind::Subscript(s) if s.getter.is_none() && s.setter.is_none() => info.has_subscript = true,
                        _ => {}
                    }
                }
                // (an undeclared primary associated type is an error: `protocol.rs` reports it)
                if p.inherits.is_empty() {
                    let declared = info.assoc_types.clone();
                    info.primary.retain(|n| declared.contains(n));
                }
                self.protocols.insert(name.clone(), info);
                for m in &p.members {
                    self.item(m, Some(&name));
                }
            }
            ItemKind::Extension(x) => {
                let owner_name = type_head_name(&x.ty).unwrap_or_default();
                self.conforms(&owner_name, &x.inherits);
                if item.mods.unchecked_sendable.is_some() {
                    self.unchecked_extensions.insert(owner_name.clone());
                }
                if let Some(written) = text_extension_owner(item, &owner_name) {
                    for m in x.members.iter().filter(|m| !m.mods.is_static) {
                        let key = match &m.kind {
                            ItemKind::Func(f) => Some(mangle(&f.name.name, &param_labels(&f.params))),
                            ItemKind::Var(v) if v.getter.is_some() => match &v.pattern.kind {
                                PatternKind::Ident(id) => Some(id.name.clone()),
                                _ => None,
                            },
                            _ => None,
                        };
                        if let Some(k) = key {
                            self.text_ext_members.insert((written.clone(), k));
                        }
                    }
                }
                if item.attrs.iter().any(|a| a.path.len() == 1 && a.name.name == "_arrayLike") {
                    for m in &x.members {
                        if let ItemKind::Func(f) = &m.kind {
                            self.array_like_members.insert(mangle(&f.name.name, &param_labels(&f.params)));
                        }
                    }
                }
                for m in &x.members {
                    self.item(m, Some(&owner_name));
                }
                // protocol extensions add default methods to the protocol's method set
                if let Some(p) = self.protocols.get_mut(&owner_name) {
                    for m in &x.members {
                        if let ItemKind::Func(f) = &m.kind {
                            let k = mangle(&f.name.name, &param_labels(&f.params));
                            if !p.methods.contains(&k) {
                                p.ext_only.insert(k.clone());
                            }
                            p.methods.insert(k);
                        }
                        // (an initializer too: `init?(from:)` in `extension Model` is the
                        // default of a refined protocol's requirement)
                        if let ItemKind::Init(i) = &m.kind {
                            let k = init_mangled(i);
                            if !p.methods.contains(&k) {
                                p.ext_only.insert(k.clone());
                            }
                            p.methods.insert(k);
                        }
                        if let ItemKind::Var(v) = &m.kind
                            && let PatternKind::Ident(id) = &v.pattern.kind {
                                if !p.properties.contains(&id.name) {
                                    p.ext_only.insert(id.name.clone());
                                }
                                p.properties.insert(id.name.clone());
                            }
                    }
                }
            }
            ItemKind::TypeAlias(t) => {
                if let Some(o) = owner
                    && t.generics.params.is_empty()
                {
                    self.member_aliases.entry(o.to_string()).or_default().insert(t.name.name.clone(), t.ty.clone());
                }
                self.types.insert(t.name.name.clone());
                self.typealiases.insert(t.name.name.clone());
                if t.generics.params.is_empty() {
                    self.alias_targets.insert(t.name.name.clone(), t.ty.clone());
                } else {
                    let ps = t.generics.params.iter().map(|p| p.name.name.clone()).collect();
                    self.generic_aliases.insert(t.name.name.clone(), (ps, t.ty.clone()));
                }
            }
            ItemKind::Subscript(s) => {
                if let Some(o) = owner {
                    let v = self.subscripts.entry(o.to_string()).or_default();
                    v.push(SubscriptInfo { params: s.params.clone(), ret: s.ret.clone(), settable: s.setter.is_some(), index: v.len(), kw_span: s.kw_span, generics: s.generics.params.iter().map(|p| p.name.name.clone()).collect(), direct: false });
                }
            }
            ItemKind::Import(path) if owner.is_none() && path.len() >= 2 => {
                let segs: Vec<String> = path.iter().map(|i| i.name.clone()).collect();
                if matches!(segs[0].as_str(), "std" | "core") && (segs.len() == 2 || STD_MODULES.contains(&segs[1..].join(".").as_str())) {
                    self.imported_modules.insert(segs[segs.len() - 1].clone(), segs.clone());
                }
                self.imported_items.insert(segs[segs.len() - 1].clone());
            }
            ItemKind::Stmt(_) | ItemKind::Import(_) | ItemKind::AssociatedType(_) | ItemKind::Deinit(_) => {}
        }
    }

    fn conforms(&mut self, name: &str, inherits: &[Type]) {
        let v = self.conformances.entry(name.to_string()).or_default();
        v.extend(inherits.iter().filter_map(type_head_name));
    }

    /// For an associated type `name` of a value bound by `protos`: the protocol of this program
    /// that declares it, when its projection must be written `<T as P>::name`, because a trait
    /// the protocols refine that is not one of the program's (`Iterator`, `Add`, the runtime's
    /// `SubscriptGet`) may have an associated type of the same name (`Item`, `Output`, `Value`),
    /// which would make `T::name` ambiguous (E0221) or cyclic (E0391).
    pub fn assoc_qualifier(&self, protos: &[String], name: &str) -> Option<String> {
        let mut chain: Vec<String> = vec![];
        for p in protos {
            for q in self.owners_for(p) {
                if !chain.contains(&q) {
                    chain.push(q);
                }
            }
        }
        let mut decl = chain.iter().filter(|p| self.types.contains(*p) && self.protocols.get(*p).is_some_and(|i| i.assoc_types.contains(name)));
        let d = decl.next()?.clone();
        if decl.next().is_some() {
            return None;
        }
        chain.iter().any(|p| self.protocols.get(p).is_none_or(|i| i.has_subscript || i.has_operator)).then_some(d)
    }

    /// `name` and every protocol it conforms to, transitively (for member lookup).
    pub fn owners_for(&self, name: &str) -> Vec<String> {
        let mut out = vec![name.to_string()];
        let mut i = 0;
        while i < out.len() {
            if let Some(ps) = self.conformances.get(&out[i]) {
                for p in ps {
                    if !out.contains(p) {
                        out.push(p.clone());
                    }
                }
            }
            i += 1;
        }
        out
    }

    /// For a member that an extension of protocol `proto` declares without it being a requirement
    /// of `proto`: the protocol `proto` refines that also has a member with this key (#121).
    pub fn shadowed_by_ext(&self, proto: &str, key: &str) -> Option<String> {
        if !self.protocols.get(proto).is_some_and(|p| p.ext_only.contains(key)) {
            return None;
        }
        self.owners_for(proto)
            .into_iter()
            .skip(1)
            .find(|a| {
                self.protocols.get(a).is_some_and(|p| p.methods.contains(key) || p.properties.contains(key))
                    // the protocol whose trait declares the member, not another shadowing one
                    && self.shadowed_by_ext(a, key).is_none()
            })
    }

    /// Is the parent member a shadowing extension member of `proto` replaces a requirement?
    /// Then the shadowing member is a witness, dispatched dynamically (#121); otherwise both are
    /// extension members, dispatched statically (#198).
    pub fn shadows_requirement(&self, proto: &str, key: &str) -> bool {
        self.shadowed_by_ext(proto, key).is_some_and(|a| self.protocols.get(&a).is_some_and(|p| p.is_witness(key)))
    }

    /// Methods named `base` declared on `name` or on a protocol it conforms to.
    pub fn methods_on(&self, name: &str, base: &str) -> Vec<&FuncInfo> {
        let owners = self.owners_for(name);
        let Some(all) = self.methods_by_base.get(base) else { return vec![] };
        let by_owner = self.methods_by_owner.get_or_init(|| {
            let mut m: HashMap<String, HashMap<String, Vec<usize>>> = HashMap::default();
            for (b, v) in &self.methods_by_base {
                let slots = m.entry(b.clone()).or_default();
                for (i, (o, _)) in v.iter().enumerate() {
                    slots.entry(o.clone()).or_default().push(i);
                }
            }
            m
        });
        let mut at: Vec<usize> = by_owner.get(base).map(|slots| owners.iter().filter_map(|o| slots.get(o)).flatten().copied().collect()).unwrap_or_default();
        // (in declaration order, as when filtered)
        at.sort_unstable();
        at.dedup();
        let mut v: Vec<(&String, &FuncInfo)> = at.into_iter().map(|i| (&all[i].0, &all[i].1)).collect();
        // a class's own declaration before its superclass's: a covariant override returns
        // another type (#350)
        if self.hierarchy.superclass.contains_key(name) {
            v.sort_by_key(|(o, _)| owners.iter().position(|x| x == *o));
        }
        v.into_iter().map(|(_, f)| f).collect()
    }

    /// Declared type of a property of `name` (own or from a conformed protocol).
    pub fn property_type(&self, name: &str, prop: &str) -> Option<&Type> {
        self.owners_for(name).iter().find_map(|o| self.member_types.get(o)?.get(prop))
    }

    /// Is a call with this mangled name (free function or method) known to throw?
    pub fn throws(&self, mangled: &str, is_method: bool) -> bool {
        if is_method {
            self.methods.get(mangled).is_some_and(|v| v.iter().any(|f| f.throws))
        } else {
            self.funcs.get(mangled).is_some_and(|f| f.throws)
        }
    }

    /// Parameter modes for a call, when unambiguous.
    pub fn modes(&self, mangled: &str, is_method: bool) -> Option<Vec<ParamMode>> {
        if is_method {
            let infos = self.methods.get(mangled)?;
            let first = infos.first()?;
            infos.iter().all(|f| f.modes == first.modes).then(|| first.modes.clone())
        } else {
            self.funcs.get(mangled).map(|f| f.modes.clone())
        }
    }

    /// Resolve a `.case` name to its enum, if unique across the crate.
    pub fn resolve_case(&self, case: &str) -> Option<(&str, &CaseInfo)> {
        let owners = self.cases_by_name.get(case)?;
        if owners.len() != 1 {
            return None;
        }
        self.case_in(&owners[0], case)
    }

    pub fn case_in(&self, enum_name: &str, case: &str) -> Option<(&str, &CaseInfo)> {
        let (name, cases) = self.enums.get_key_value(enum_name)?;
        cases.iter().find(|(n, _)| n == case).map(|(_, c)| (name.as_str(), c))
    }

    /// Candidates for a call by base name. Methods are filtered to non-static/static as asked.
    pub fn candidates(&self, base: &str, method: bool) -> Vec<&FuncInfo> {
        if method {
            self.methods_by_base.get(base).map(|v| v.iter().map(|(_, f)| f).collect()).unwrap_or_default()
        } else {
            self.funcs_by_base.get(base).map(|v| v.iter().collect()).unwrap_or_default()
        }
    }

    /// Subscripts of `name` taking `argc` indices.
    /// The subscript of `name` taking these index labels (`s[wrap: x]`), else the first one with
    /// as many indices (whose labels the caller then checks).
    pub fn subscript_on(&self, name: &str, labels: &[Option<&str>]) -> Option<&SubscriptInfo> {
        let subs = self.subscripts.get(name)?;
        subs.iter()
            .find(|s| s.params.len() == labels.len() && s.params.iter().zip(labels).all(|(p, l)| p.label.as_ref().map(|x| x.name.as_str()) == *l))
            .or_else(|| subs.iter().find(|s| s.params.len() == labels.len()))
    }

    pub fn is_stored_field(&self, name: &str) -> bool {
        self.stored_fields.contains(name)
    }
}

/// Names (and declared types) bound by a stored-property pattern.
pub fn stored_names(p: &Pattern, ty: Option<&Type>) -> Vec<(String, Option<Type>)> {
    match &p.kind {
        PatternKind::Ident(id) => vec![(id.name.clone(), ty.cloned())],
        PatternKind::Typed(inner, t) => stored_names(inner, Some(t)),
        PatternKind::Binding { inner, .. } => stored_names(inner, ty),
        PatternKind::Tuple(ps) => {
            let tys: Vec<Option<Type>> = match ty.map(|t| &t.kind) {
                Some(TypeKind::Tuple(ts, _)) if ts.len() == ps.len() => ts.iter().cloned().map(Some).collect(),
                _ => vec![None; ps.len()],
            };
            ps.iter().zip(tys).flat_map(|(p, t)| stored_names(p, t.as_ref())).collect()
        }
        _ => vec![],
    }
}

/// Does `t` mention any of `names`?
/// Does an `indirect` payload of type `t` need a pointer? Not when the type cannot contain the
/// enum by value: a scalar, a `String`, or a collection (already on the heap).
pub fn needs_box(t: &Type) -> bool {
    match &t.kind {
        TypeKind::Array(_) | TypeKind::Dictionary(..) | TypeKind::Any(_) | TypeKind::Function { .. } => false,
        TypeKind::Optional(i) => needs_box(i),
        TypeKind::Path(segs) if segs.len() == 1 => !matches!(
            segs[0].name.name.as_str(),
            "Int" | "Int8" | "Int16" | "Int32" | "Int64" | "UInt" | "UInt8" | "UInt16" | "UInt32" | "UInt64" | "Double" | "Float"
                | "Bool" | "String" | "Character" | "Set" | "Array" | "Dictionary"
        ),
        _ => true,
    }
}

/// An `indirect` enum's payloads are `Rc`s unless a payload holds an `any P`: such an enum is not
/// `Clone`, and taking a payload out of a shared `Rc` needs `Clone`.
fn indirect_rc(e: &EnumDecl) -> bool {
    fn has_any(t: &Type) -> bool {
        match &t.kind {
            TypeKind::Any(_) => true,
            TypeKind::Array(e) | TypeKind::Optional(e) => has_any(e),
            TypeKind::Dictionary(k, v) => has_any(k) || has_any(v),
            TypeKind::Tuple(ts, _) => ts.iter().any(has_any),
            TypeKind::Path(segs) => segs.iter().any(|s| s.generic_args.iter().any(has_any)),
            _ => false,
        }
    }
    !e.cases.iter().any(|c| c.payload.iter().flatten().any(|p| has_any(&p.ty)))
}

pub fn mentions_any(t: &Type, names: &[String]) -> bool {
    match &t.kind {
        TypeKind::Path(segs) => segs.iter().any(|s| names.contains(&s.name.name) || s.generic_args.iter().any(|a| mentions_any(a, names))),
        TypeKind::Array(e) | TypeKind::Optional(e) => mentions_any(e, names),
        TypeKind::Dictionary(k, v) => mentions_any(k, names) || mentions_any(v, names),
        TypeKind::Tuple(ts, _) => ts.iter().any(|t| mentions_any(t, names)),
        TypeKind::Function { params, ret, .. } => params.iter().any(|t| mentions_any(t, names)) || mentions_any(ret, names),
        _ => false,
    }
}

/// Swift type of a literal initializer (`static let x = 5`).
pub fn swift_literal_type(e: &Expr) -> Option<Type> {
    let n = match &e.kind {
        ExprKind::Int(_) => "Int",
        ExprKind::Float(_) => "Double",
        ExprKind::Str(_) => "String",
        ExprKind::Bool(_) => "Bool",
        ExprKind::Unary(UnOp::Neg, i) => return swift_literal_type(i),
        _ => return None,
    };
    Some(named_type(n))
}

/// The type a constructor call creates (`Point(x: 0)`, `Box<Int>()`), for an unannotated stored
/// property of a class. Primitive conversions (`Int("1")` is failable) are not guessed.
pub fn constructed_type(e: &Expr) -> Option<Type> {
    let ExprKind::Call(c, _) = &e.kind else { return None };
    let ExprKind::Ident(id, g) = &c.kind else { return None };
    if !id.name.starts_with(|c: char| c.is_uppercase()) || RAW_TYPES.contains(&id.name.as_str()) {
        return None;
    }
    Some(Type { kind: TypeKind::Path(vec![PathSegment { name: id.clone(), generic_args: g.clone() }]), span: id.span })
}

/// A one-segment type path with no span (`Int`, `String`, a crate type name).
pub fn named_type(n: &str) -> Type {
    Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n.to_string(), span: Span::DUMMY }, generic_args: vec![] }]), span: Span::DUMMY }
}

/// `Foo<Int>` / `Foo` → "Foo"; `[Int]` → "Array"; `Int?` → "Optional"
/// The text type an `extension String` was written for: `Substring` or `StringProtocol` when
/// `main.rs` marked it `@_textExtension(Substring)`, else `String`; `None` for another type's.
pub fn text_extension_owner(item: &Item, head: &str) -> Option<String> {
    if head != "String" {
        return None;
    }
    let marked = item.attrs.iter().find(|a| a.path.len() == 1 && a.name.name == "_textExtension").and_then(|a| a.args.first());
    Some(marked.map_or_else(|| "String".to_string(), |a| a.name.clone()))
}

pub fn type_head_name(t: &Type) -> Option<String> {
    match &t.kind {
        TypeKind::Path(segs) => segs.last().map(|s| s.name.name.clone()),
        TypeKind::Array(_) => Some("Array".into()),
        TypeKind::Dictionary(..) => Some("Dictionary".into()),
        TypeKind::Optional(_) => Some("Optional".into()),
        TypeKind::SelfType => Some("Self".into()),
        _ => None,
    }
}

/// Each generic parameter with the protocols it is constrained to, inline (`<S: Sequence>`) or in
/// the `where` clause (`where S: Sequence`).
fn generic_bounds(g: &Generics) -> Vec<(String, Vec<String>)> {
    let names = |ts: &[Type]| -> Vec<String> {
        let mut out = vec![];
        for t in ts {
            match &t.kind {
                TypeKind::Composition(ps) => out.extend(ps.iter().filter_map(type_head_name)),
                _ => out.extend(type_head_name(t)),
            }
        }
        out
    };
    let mut out: Vec<(String, Vec<String>)> = g.params.iter().map(|p| (p.name.name.clone(), names(&p.bounds))).collect();
    for r in &g.where_clause {
        if let Requirement::Conforms(t, ps) = r
            && let TypeKind::Path(segs) = &t.kind
            && let [seg] = segs.as_slice()
            && let Some((_, b)) = out.iter_mut().find(|(n, _)| *n == seg.name.name)
        {
            b.extend(names(ps));
        }
    }
    out
}

/// The modules of `std` and `core` below the first level (`std.collections.hash_map`), which
/// `import` brings in with a glob; any other path of three or more segments is one item.
/// `tests/run/import_std_modules.swift` imports every entry, so the gate catches a module a
/// toolchain update removes.
pub const STD_MODULES: &[&str] = &[
    "collections.binary_heap",
    "collections.btree_map",
    "collections.btree_set",
    "collections.hash_map",
    "collections.hash_set",
    "collections.linked_list",
    "collections.vec_deque",
    "f32.consts",
    "f64.consts",
    "io.prelude",
    "os.fd",
    "os.raw",
    "os.unix",
    "os.unix.ffi",
    "os.unix.fs",
    "os.unix.net",
    "os.unix.process",
    "sync.atomic",
    "sync.mpsc",
];

