//! `lazy var` stored properties.
//!
//! `lazy var depth: Int = expr` becomes a stored property holding a `rustyswift_rt::LazyVar`
//! (empty until the first read) and a computed property that reads it, computing `expr` the
//! first time:
//!
//! ```swift
//! var __lazy·depth: __TsLazy·<Int> = __TsLazy·()
//! var depth: Int {
//!     get { self.__lazy·depth.ts_lazy_get { expr } }
//!     set { self.__lazy·depth = __TsLazy·(newValue) }
//! }
//! ```
//!
//! The getter takes `&self` (the storage is a `OnceCell`), so it works in a struct's
//! non-mutating context and in a class. `expr` can use `self`, as in Swift.

use rustyswift_syntax::{Diagnostic, Span};
use rustyswift_syntax::ast::*;

use crate::module::Unit;

/// The storage type's name in the rewritten AST (`lower::ty` maps it to `rustyswift_rt::LazyVar`).
/// (`·`: a name source code cannot spell, like the storage property's)
pub const STORAGE: &str = "__TsLazy·";

/// The storage property of `lazy var name`: a name source code cannot spell (`·`), so it
/// collides with no member.
pub fn storage_name(name: &str) -> String {
    format!("{STORAGE_PREFIX}{name}")
}

pub const STORAGE_PREFIX: &str = "__lazy·";

pub fn desugar(units: &mut [Unit], externals: &mut [Unit]) -> Vec<Diagnostic> {
    let mut diags = vec![];
    for u in units.iter_mut().chain(externals.iter_mut()) {
        for item in &mut u.file.items {
            let members = match &mut item.kind {
                ItemKind::Struct(d) | ItemKind::Class(d) => &mut d.members,
                ItemKind::Enum(d) => &mut d.members,
                ItemKind::Extension(d) => &mut d.members,
                // a requirement cannot be `lazy`
                ItemKind::Protocol(d) => {
                    for m in &d.members {
                        if let Some(sp) = m.mods.lazy {
                            diags.push(Diagnostic::error(sp, "'lazy' cannot be used on a protocol requirement").with_suggestion(sp, "", "remove it"));
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            if !members.iter().any(|m| m.mods.lazy.is_some()) {
                continue;
            }
            let old = std::mem::take(members);
            for m in old {
                match m.mods.lazy {
                    Some(sp) => match rewrite(m, sp) {
                        Ok([storage, prop]) => {
                            members.push(storage);
                            members.push(prop);
                        }
                        Err(d) => diags.push(d),
                    },
                    None => members.push(m),
                }
            }
        }
        // a `lazy` declaration anywhere else (a local, a global, a `static`) is an error
        for item in &u.file.items {
            if let Some(sp) = item.mods.lazy {
                diags.push(Diagnostic::error(sp, "`lazy` is only supported on a stored property of a struct or class").with_note("a global or `static` variable is already initialized when it is first used"));
            }
        }
    }
    diags
}

fn rewrite(mut m: Item, lazy_sp: Span) -> Result<[Item; 2], Diagnostic> {
    let sp = m.span;
    let ItemKind::Var(v) = &mut m.kind else {
        return Err(Diagnostic::error(lazy_sp, "`lazy` may only be used on `var`"));
    };
    if m.mods.is_static {
        return Err(Diagnostic::error(lazy_sp, "`lazy` cannot be used on a `static` property").with_note("a `static` property is already initialized when it is first used"));
    }
    if v.is_let {
        return Err(Diagnostic::error(lazy_sp, "'lazy' cannot be used on a let").with_suggestion(lazy_sp, "", "remove it"));
    }
    if v.getter.is_some() || v.setter.is_some() {
        return Err(Diagnostic::error(lazy_sp, "'lazy' cannot be used on a computed property"));
    }
    if v.will_set.is_some() || v.did_set.is_some() {
        return Err(Diagnostic::error(lazy_sp, "`lazy` properties with observers are not supported in rustyswift"));
    }
    let PatternKind::Ident(name) = &v.pattern.kind else {
        return Err(Diagnostic::error(v.pattern.span, "a `lazy` property must be a single name"));
    };
    let Some(init) = v.init.take() else {
        return Err(Diagnostic::error(lazy_sp, "lazy properties must have an initializer"));
    };
    let Some(ty) = v.ty.clone().or_else(|| literal_type(&init)) else {
        return Err(Diagnostic::error(v.pattern.span, format!("cannot infer the type of lazy property `{}` from its initializer", name.name))
            .with_note(format!("add a type annotation: `lazy var {}: <Type> = …`", name.name)));
    };
    let name = name.clone();
    let e = |kind: ExprKind| Expr { kind, span: sp };
    let id = |n: &str| Ident { name: n.to_string(), span: sp };
    let store = storage_name(&name.name);
    let self_store = || e(ExprKind::Member(Box::new(e(ExprKind::SelfValue)), id(&store)));
    let lazy_ty = Type { kind: TypeKind::Path(vec![PathSegment { name: id(STORAGE), generic_args: vec![ty.clone()] }]), span: sp };
    let new_storage = |args: Vec<Expr>| {
        e(ExprKind::Call(Box::new(e(ExprKind::Ident(id(STORAGE), vec![]))), args.into_iter().map(|value| Arg { label: None, value, span: sp }).collect()))
    };
    let storage = Item {
        attrs: vec![],
        vis: Visibility::Default,
        mods: Modifiers::default(),
        kind: ItemKind::Var(VarDecl {
            is_let: false,
            pattern: Pattern { kind: PatternKind::Ident(id(&store)), span: sp },
            ty: Some(lazy_ty),
            init: Some(new_storage(vec![])),
            getter: None,
            setter: None,
            will_set: None,
            did_set: None,
            settable: false,
        }),
        span: sp,
    };
    let init_sp = init.span;
    let closure = Closure { key_path: None, global_actor: None, sendable: false, captures: vec![], params: None, effects: Effects::default(), ret: None, body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(init), span: init_sp }], span: init_sp } };
    let get = e(ExprKind::Call(
        Box::new(e(ExprKind::Member(Box::new(self_store()), id("ts_lazy_get")))),
        vec![Arg { label: None, value: e(ExprKind::Closure(Box::new(closure))), span: sp }],
    ));
    let set = e(ExprKind::Assign(AssignOp::Assign, Box::new(self_store()), Box::new(new_storage(vec![e(ExprKind::Ident(id("newValue"), vec![]))]))));
    v.ty = Some(ty);
    v.getter = Some(Block { stmts: vec![Stmt { kind: StmtKind::Expr(get), span: sp }], span: sp });
    v.setter = Some(Accessor { param: None, body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(set), span: sp }], span: sp }, span: sp });
    m.mods.lazy = None;
    Ok([storage, m])
}

/// The type of a literal initializer, or of a call of a type's initializer (`Formatter()`).
pub(crate) fn literal_type(e: &Expr) -> Option<Type> {
    let path = |n: &str| Some(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n.to_string(), span: e.span }, generic_args: vec![] }]), span: e.span });
    match &e.kind {
        ExprKind::Int(_) => path("Int"),
        ExprKind::Float(_) => path("Double"),
        ExprKind::Str(_) => path("String"),
        ExprKind::Bool(_) => path("Bool"),
        ExprKind::Call(callee, _) => match &callee.kind {
            ExprKind::Ident(id, g) if id.name.starts_with(char::is_uppercase) => {
                Some(Type { kind: TypeKind::Path(vec![PathSegment { name: id.clone(), generic_args: g.clone() }]), span: e.span })
            }
            _ => None,
        },
        _ => None,
    }
}
