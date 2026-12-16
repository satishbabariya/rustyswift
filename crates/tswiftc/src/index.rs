//! Crate-wide declaration index: a pre-pass over the tswift AST that records what the
//! lowering needs but cannot see locally (labels → mangled names, struct fields, enum
//! cases, which functions throw, parameter conventions). It is a symbol table keyed by
//! names visible in the syntax, not type inference.
#![allow(dead_code)] // some recorded facts are only used by later lowering passes

use std::collections::{HashMap, HashSet};

use tswift_syntax::Span;
use tswift_syntax::ast::*;

/// `f(a:b:)` → `f__a_b`; unlabeled params contribute "" (`insert(_:at:)` → `insert___at`);
/// all-unlabeled (or no params) keeps the base name.
pub fn mangle(base: &str, labels: &[Option<String>]) -> String {
    if labels.iter().all(|l| l.is_none()) {
        return base.to_string();
    }
    let parts: Vec<&str> = labels.iter().map(|l| l.as_deref().unwrap_or("")).collect();
    format!("{base}__{}", parts.join("_"))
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
    /// `mutating func`
    pub mutating: bool,
    /// `rethrows`: a call without `try` is unwrapped (its closure arguments do not throw)
    pub rethrows: bool,
}

#[derive(Clone, Debug, Default)]
pub struct StructInfo {
    pub fields: Vec<(String, Option<Type>)>,
    /// stored-property default values (`var x = 0`)
    pub field_defaults: HashMap<String, Expr>,
    /// mangled names of explicit `init`s
    pub inits: Vec<String>,
    pub generic_params: Vec<String>,
    /// an `init` is declared in the struct's body (otherwise only in extensions, which keep
    /// the memberwise initializer, as in Swift)
    pub body_init: bool,
}

#[derive(Clone, Debug)]
pub struct CaseInfo {
    pub enum_name: String,
    /// `None` → no payload; `Some(labels)` per payload element
    pub payload: Option<Vec<Option<String>>>,
    /// declared payload types, parallel to `payload` (`None` where it mentions the enum's
    /// generic parameters)
    pub payload_types: Vec<Option<Type>>,
    pub indirect: bool,
}

impl CaseInfo {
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
    pub assoc_types: HashSet<String>,
    /// primary associated types, in order (`protocol P<Element>`)
    pub primary: Vec<String>,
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
    /// `(type, name)` of static stored properties whose initializer is not a Rust constant
    /// expression (`static let names = ["a"]`): lowered to an associated function `names()`
    pub lazy_statics: HashSet<(String, String)>,
    /// struct / enum / protocol / typealias names declared in the crate
    pub types: HashSet<String>,
    pub typealiases: HashSet<String>,
    /// explicit initializers per type
    pub inits: HashMap<String, Vec<FuncInfo>>,
    /// type (or protocol) name → property name → declared type (stored, computed, static)
    pub member_types: HashMap<String, HashMap<String, Type>>,
    /// type name → protocols it conforms to (declaration and extensions); protocol → inherited protocols
    pub conformances: HashMap<String, Vec<String>>,
    /// non-generic `typealias A = T` → T
    pub alias_targets: HashMap<String, Type>,
    /// type name → its `subscript` declarations
    pub subscripts: HashMap<String, Vec<SubscriptInfo>>,
    /// type name → properties assigned through `ts_set_<name>` (computed setters, observed stored properties)
    pub setters: HashMap<String, HashSet<String>>,
    /// every property name in `setters`
    pub setter_names: HashSet<String>,
}

#[derive(Clone, Debug)]
pub struct SubscriptInfo {
    pub params: Vec<Param>,
    pub ret: Type,
    pub settable: bool,
    /// position among the type's subscripts (names the lowered accessors)
    pub index: usize,
    pub kw_span: Span,
}

impl Index {
    pub fn build(file: &File) -> Index {
        let mut ix = Index::default();
        for item in &file.items {
            ix.item(item, None);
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
            mutating: false,
            rethrows: effects.rethrows,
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
    pub fn static_is_const(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => true,
            ExprKind::Unary(_, x) | ExprKind::Paren(x) => self.static_is_const(x),
            ExprKind::Call(c, args) => {
                (matches!(&c.kind, ExprKind::SelfType) || matches!(&c.kind, ExprKind::Ident(id, _) if self.types.contains(&id.name)))
                    && args.iter().all(|a| self.static_is_const(&a.value))
            }
            _ => false,
        }
    }

    fn item(&mut self, item: &Item, owner: Option<&str>) {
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
                    if item.mods.is_static && v.getter.is_none() && v.init.as_ref().is_some_and(|e| !self.static_is_const(e)) {
                        self.lazy_statics.insert((owner.unwrap_or("").to_string(), n.clone()));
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
                let name = info.mangled.clone();
                match owner {
                    None => {
                        self.funcs_by_base.entry(info.base.clone()).or_default().push(info.clone());
                        self.funcs.insert(name, info);
                    }
                    Some(o) => {
                        self.methods_by_base.entry(info.base.clone()).or_default().push((o.to_string(), info.clone()));
                        self.methods.entry(name).or_default().push(info);
                    }
                }
            }
            ItemKind::Init(init) => {
                let mut info = Self::func_info("init", &init.params, &init.effects, None, true);
                info.failable = init.failable;
                info.generics = init.generics.params.iter().map(|p| p.name.name.clone()).collect();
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
                    self.setters.entry(o.to_string()).or_default().insert(id.name.clone());
                    self.setter_names.insert(id.name.clone());
                }
                if owner.is_some() {
                    if v.getter.is_some() || (v.init.is_none() && v.ty.is_some() && self.protocols.contains_key(owner.unwrap_or(""))) {
                        if let PatternKind::Ident(id) = &v.pattern.kind {
                            self.computed.insert(id.name.clone());
                        }
                    }
                }
            }
            ItemKind::Struct(s) => {
                let name = s.name.name.clone();
                self.types.insert(name.clone());
                self.conforms(&name, &s.inherits);
                let mut info = StructInfo {
                    generic_params: s.generics.params.iter().map(|p| p.name.name.clone()).collect(),
                    body_init: s.members.iter().any(|m| matches!(m.kind, ItemKind::Init(_))),
                    ..Default::default()
                };
                for m in &s.members {
                    if let ItemKind::Var(v) = &m.kind {
                        if v.getter.is_none() && !m.mods.is_static {
                            let names = stored_names(&v.pattern, v.ty.as_ref());
                            if let (Some(init), [(n, _)]) = (&v.init, names.as_slice()) {
                                info.field_defaults.insert(n.clone(), init.clone());
                            }
                            for (n, ty) in names {
                                self.stored_fields.insert(n.clone());
                                info.fields.push((n, ty));
                            }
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
                let generics: Vec<String> = e.generics.params.iter().map(|p| p.name.name.clone()).collect();
                let mut cases = vec![];
                for c in &e.cases {
                    let info = CaseInfo {
                        enum_name: name.clone(),
                        payload: c.payload.as_ref().map(|ps| ps.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect()),
                        payload_types: c
                            .payload
                            .as_ref()
                            .map(|ps| ps.iter().map(|p| (!mentions_any(&p.ty, &generics)).then(|| p.ty.clone())).collect())
                            .unwrap_or_default(),
                        indirect: c.indirect || item.mods.is_indirect,
                    };
                    self.cases_by_name.entry(c.name.name.clone()).or_default().push(name.clone());
                    cases.push((c.name.name.clone(), info));
                }
                self.enums.insert(name.clone(), cases);
                // `enum E: Int` (a raw-value type): the synthesized failable `init(rawValue:)`
                if let Some(raw) = e.inherits.first()
                    && let TypeKind::Path(segs) = &raw.kind
                    && segs.len() == 1
                    && RAW_TYPES.contains(&segs[0].name.name.as_str())
                {
                    let label = Ident { name: "rawValue".into(), span: raw.span };
                    let p = Param { label: Some(label.clone()), name: Some(label), mode: ParamMode::Owned, ty: raw.clone(), default: None, variadic: false, span: raw.span };
                    let mut info = Self::func_info("init", &[p], &Effects::default(), Some(&named_type(&name)), true);
                    info.failable = true;
                    self.inits.entry(name.clone()).or_default().push(info.clone());
                    self.methods_by_base.entry("init".into()).or_default().push((name.clone(), info));
                }
                for m in &e.members {
                    self.item(m, Some(&name));
                }
            }
            ItemKind::Protocol(p) => {
                let name = p.name.name.clone();
                self.types.insert(name.clone());
                self.conforms(&name, &p.inherits);
                let mut info = ProtocolInfo { primary: p.primary.iter().map(|i| i.name.clone()).collect(), ..Default::default() };
                for m in &p.members {
                    match &m.kind {
                        ItemKind::Func(f) => {
                            info.methods.insert(mangle(&f.name.name, &param_labels(&f.params)));
                        }
                        ItemKind::Init(i) => {
                            info.methods.insert(mangle("init", &param_labels(&i.params)));
                        }
                        ItemKind::Var(v) => {
                            if let PatternKind::Ident(id) = &v.pattern.kind {
                                info.properties.insert(id.name.clone());
                                self.computed.insert(id.name.clone());
                            }
                        }
                        ItemKind::AssociatedType(a) => {
                            info.assoc_types.insert(a.name.name.clone());
                        }
                        _ => {}
                    }
                }
                self.protocols.insert(name.clone(), info);
                for m in &p.members {
                    self.item(m, Some(&name));
                }
            }
            ItemKind::Extension(x) => {
                let owner_name = type_head_name(&x.ty).unwrap_or_default();
                self.conforms(&owner_name, &x.inherits);
                for m in &x.members {
                    self.item(m, Some(&owner_name));
                }
                // protocol extensions add default methods to the protocol's method set
                if let Some(p) = self.protocols.get_mut(&owner_name) {
                    for m in &x.members {
                        if let ItemKind::Func(f) = &m.kind {
                            p.methods.insert(mangle(&f.name.name, &param_labels(&f.params)));
                        }
                        if let ItemKind::Var(v) = &m.kind {
                            if let PatternKind::Ident(id) = &v.pattern.kind {
                                p.properties.insert(id.name.clone());
                            }
                        }
                    }
                }
            }
            ItemKind::TypeAlias(t) => {
                self.types.insert(t.name.name.clone());
                self.typealiases.insert(t.name.name.clone());
                if t.generics.params.is_empty() {
                    self.alias_targets.insert(t.name.name.clone(), t.ty.clone());
                }
            }
            ItemKind::Subscript(s) => {
                if let Some(o) = owner {
                    let v = self.subscripts.entry(o.to_string()).or_default();
                    v.push(SubscriptInfo { params: s.params.clone(), ret: s.ret.clone(), settable: s.setter.is_some(), index: v.len(), kw_span: s.kw_span });
                }
            }
            ItemKind::Stmt(_) | ItemKind::Import(_) | ItemKind::AssociatedType(_) => {}
        }
    }

    fn conforms(&mut self, name: &str, inherits: &[Type]) {
        let v = self.conformances.entry(name.to_string()).or_default();
        v.extend(inherits.iter().filter_map(type_head_name));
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

    /// Methods named `base` declared on `name` or on a protocol it conforms to.
    pub fn methods_on(&self, name: &str, base: &str) -> Vec<&FuncInfo> {
        let owners = self.owners_for(name);
        self.methods_by_base.get(base).map(|v| v.iter().filter(|(o, _)| owners.contains(o)).map(|(_, f)| f).collect()).unwrap_or_default()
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
    pub fn subscript_on(&self, name: &str, argc: usize) -> Option<&SubscriptInfo> {
        self.subscripts.get(name)?.iter().find(|s| s.params.len() == argc)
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

/// A one-segment type path with no span (`Int`, `String`, a crate type name).
pub fn named_type(n: &str) -> Type {
    Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n.to_string(), span: Span::DUMMY }, generic_args: vec![] }]), span: Span::DUMMY }
}

/// `Foo<Int>` / `Foo` → "Foo"; `[Int]` → "Array"; `Int?` → "Optional"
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
