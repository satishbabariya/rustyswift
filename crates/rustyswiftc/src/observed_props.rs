//! Property observers (`willSet`/`didSet`) on the stored properties of a class (and the
//! inferred type of a struct's observed property).
//!
//! `var count = 0 { didSet { … } }` in a class becomes a stored property holding the value and a
//! computed property whose setter runs the observers around the store:
//!
//! ```swift
//! var __obs·count: Int = 0
//! var count: Int {
//!     get { self.__obs·count }
//!     set(newValue) {
//!         do { /* willSet */ }
//!         let oldValue = self.__obs·count
//!         self.__obs·count = newValue
//!         do { /* didSet */ }
//!     }
//! }
//! ```
//!
//! As in Swift, the observers do not run for the class's own initializers (which store the
//! value directly), and assigning the property inside its own observer stores it without
//! running them again: both use the storage. (A struct's observers are lowered directly, as a
//! `ts_set_<name>` method on the struct: `lower/item.rs`.)

use crate::fx::{HashMap, HashSet};

use rustyswift_syntax::Diagnostic;
use rustyswift_syntax::ast::*;

use crate::module::Unit;

/// The storage property of an observed property: a name source code cannot spell (`·`).
pub fn storage_name(name: &str) -> String {
    format!("__obs·{name}")
}

pub fn desugar(units: &mut [Unit], externals: &mut [Unit]) -> Vec<Diagnostic> {
    let mut diags = vec![];
    for u in units.iter_mut().chain(externals.iter_mut()) {
        for item in &mut u.file.items {
            // a struct's observed property is lowered with its declared type: one with only a
            // literal initializer gets the literal's (`var value = 0 { didSet { … } }`)
            if let ItemKind::Struct(d) = &mut item.kind {
                for m in &mut d.members {
                    if let ItemKind::Var(v) = &mut m.kind
                        && v.getter.is_none()
                        && (v.will_set.is_some() || v.did_set.is_some())
                        && v.ty.is_none()
                    {
                        v.ty = v.init.as_ref().and_then(literal_type);
                    }
                }
                continue;
            }
            let ItemKind::Class(d) = &mut item.kind else { continue };
            let observed = |m: &Item| matches!(&m.kind, ItemKind::Var(v) if v.getter.is_none() && (v.will_set.is_some() || v.did_set.is_some())) && !m.mods.is_static && m.mods.ownership.is_none() && !m.mods.subclassing.iter().any(|(k, _)| k == "override");
            if !d.members.iter().any(observed) {
                continue;
            }
            let mut map: HashMap<String, String> = HashMap::default();
            let old = std::mem::take(&mut d.members);
            for m in old {
                if !observed(&m) {
                    d.members.push(m);
                    continue;
                }
                match rewrite(m) {
                    Ok((name, storage, prop)) => {
                        map.insert(name.clone(), storage_name(&name));
                        d.members.push(storage);
                        d.members.push(prop);
                    }
                    Err((m, diag)) => {
                        diags.push(diag);
                        d.members.push(m);
                    }
                }
            }
            if map.is_empty() {
                continue;
            }
            // the class's own initializers store the value without running the observers
            for m in &mut d.members {
                if let ItemKind::Init(init) = &mut m.kind {
                    crate::file_private::rename_stored_in_init(init, &map);
                }
            }
            // and an observer's own assignments of its property store it (the setter's body
            // was renamed in `rewrite`, before the other properties were known: rename those)
            for m in &mut d.members {
                if let ItemKind::Var(v) = &mut m.kind
                    && let Some(set) = &mut v.setter
                    && set.param.as_ref().is_some_and(|p| p.name.starts_with("__obs_new·"))
                {
                    let skip: HashSet<String> = set.param.iter().map(|p| p.name.clone()).collect();
                    crate::file_private::rename_stored_in_block(&mut set.body, &map, skip);
                }
            }
        }
    }
    diags
}

type Rewritten = (String, Item, Item);

fn rewrite(mut m: Item) -> Result<Rewritten, (Item, Diagnostic)> {
    let sp = m.span;
    let ItemKind::Var(v) = &mut m.kind else { unreachable!("an observed property is a `var`") };
    let PatternKind::Ident(name) = &v.pattern.kind else {
        let d = Diagnostic::error(v.pattern.span, "an observed property needs a simple name");
        return Err((m, d));
    };
    let name = name.clone();
    let Some(ty) = v.ty.clone().or_else(|| v.init.as_ref().and_then(literal_type)) else {
        let d = Diagnostic::error(name.span, format!("cannot infer the type of observed property `{}` from its initializer", name.name))
            .with_note(format!("add a type annotation: `var {}: <Type> = …`", name.name));
        return Err((m, d));
    };
    let e = |kind: ExprKind| Expr { kind, span: sp };
    let id = |n: &str| Ident { name: n.to_string(), span: sp };
    let store = storage_name(&name.name);
    let self_store = || e(ExprKind::Member(Box::new(e(ExprKind::SelfValue)), id(&store)));
    let storage = Item {
        attrs: vec![],
        vis: Visibility::Default,
        mods: Modifiers::default(),
        kind: ItemKind::Var(VarDecl {
            is_let: false,
            pattern: Pattern { kind: PatternKind::Ident(id(&store)), span: sp },
            ty: Some(ty.clone()),
            init: v.init.take(),
            getter: None,
            setter: None,
            will_set: None,
            did_set: None,
            settable: false,
        }),
        span: sp,
    };
    // the setter's parameter has a name of its own; the observers' names bind to it
    let new_param = format!("__obs_new·{}", name.name);
    let new_name = v.will_set.as_ref().and_then(|a| a.param.clone()).unwrap_or(id("newValue"));
    let old_name = v.did_set.as_ref().and_then(|a| a.param.clone()).unwrap_or(id("oldValue"));
    let let_ = |n: &Ident, init: Expr| {
        let decl = VarDecl {
            is_let: true,
            pattern: Pattern { kind: PatternKind::Ident(n.clone()), span: sp },
            ty: None,
            init: Some(init),
            getter: None,
            setter: None,
            will_set: None,
            did_set: None,
            settable: false,
        };
        Stmt { kind: StmtKind::Item(Box::new(Item { attrs: vec![], vis: Visibility::Default, mods: Modifiers::default(), kind: ItemKind::Var(decl), span: sp })), span: sp }
    };
    let new_value = || e(ExprKind::Ident(id(&new_param), vec![]));
    let do_block = |b: &Block| Stmt { kind: StmtKind::Do { body: b.clone(), catches: vec![] }, span: b.span };
    let mut stmts = vec![];
    if let Some(w) = &v.will_set {
        let mut body = w.body.clone();
        body.stmts.insert(0, let_(&new_name, new_value()));
        stmts.push(do_block(&body));
    }
    let mut did = v.did_set.as_ref().map(|d| d.body.clone());
    if let Some(d) = &mut did
        && format!("{d:?}").contains(&format!("name: {:?}", old_name.name))
    {
        stmts.push(let_(&old_name, self_store()));
    }
    stmts.push(Stmt { kind: StmtKind::Expr(e(ExprKind::Assign(AssignOp::Assign, Box::new(self_store()), Box::new(new_value())))), span: sp });
    if let Some(d) = &did {
        stmts.push(do_block(d));
    }
    v.ty = Some(ty);
    v.getter = Some(Block { stmts: vec![Stmt { kind: StmtKind::Expr(self_store()), span: sp }], span: sp });
    v.setter = Some(Accessor { param: Some(id(&new_param)), body: Block { stmts, span: sp }, span: sp });
    v.will_set = None;
    v.did_set = None;
    Ok((name.name, storage, m))
}

/// The type of a literal initializer, or of a call of a type's initializer (`Formatter()`).
fn literal_type(e: &Expr) -> Option<Type> {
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
