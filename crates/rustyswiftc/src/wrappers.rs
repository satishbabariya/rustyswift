//! Property wrappers (`@propertyWrapper`).
//!
//! A stored property of a struct or class marked with a wrapper type,
//! `@Clamped(0...100) var level: Int = 50`, becomes the wrapper's storage and a computed
//! property that reads and writes its `wrappedValue`, as Swift defines them:
//!
//! ```swift
//! var _level: Clamped = Clamped(wrappedValue: 50, 0...100)
//! var level: Int {
//!     get { self._level.wrappedValue }
//!     set { self._level.wrappedValue = newValue }
//! }
//! ```
//!
//! A generic wrapper (`struct Clamped<Value>`) gets the property's type as its argument
//! (`Clamped<Int>`). A wrapped property without an initial value is initialized by an
//! initializer's `self.level = v` (rewritten to `self._level = Clamped(wrappedValue: v, …)`), or
//! by the struct's memberwise initializer, which takes `level: Int` as in Swift (it is written
//! out here, as the storage property's name differs from the parameter's).
//!
//! A wrapper's `projectedValue` is the computed property `$level` (settable when it is).

use std::collections::HashMap;

use rustyswift_syntax::{Diagnostic, Span};
use rustyswift_syntax::ast::*;

use crate::module::Unit;

struct Wrapper {
    /// generic parameters: 1 is filled with the property's type
    generic: usize,
    /// has an `init(wrappedValue:…)` (or no initializer: the memberwise one takes it)
    value_init: bool,
    /// has an initializer without `wrappedValue` (`init(_ range:)`, `init()`)
    plain_init: bool,
    /// the generic parameters' names
    params: Vec<String>,
    /// `var projectedValue: P`: its type and whether it has a setter
    projected: Option<(Type, bool)>,
}

pub fn desugar(units: &mut [Unit], externals: &mut [Unit]) -> Vec<Diagnostic> {
    let mut diags = vec![];
    let mut wrappers: HashMap<String, Wrapper> = HashMap::new();
    for u in units.iter_mut().chain(externals.iter_mut()) {
        for item in &mut u.file.items {
            if let ItemKind::Struct(d) | ItemKind::Class(d) = &item.kind
                && item.attrs.iter().any(|a| a.name.name == "propertyWrapper")
            {
                let inits: Vec<&InitDecl> = d.members.iter().filter_map(|m| if let ItemKind::Init(i) = &m.kind { Some(i) } else { None }).collect();
                let takes_value = |i: &&InitDecl| i.params.first().and_then(|p| p.label.as_ref()).is_some_and(|l| l.name == "wrappedValue");
                let value_init = inits.is_empty() || inits.iter().any(takes_value);
                let plain_init = inits.iter().any(|i| !takes_value(i));
                let projected = d.members.iter().find_map(|m| match &m.kind {
                    ItemKind::Var(v) if matches!(&v.pattern.kind, PatternKind::Ident(id) if id.name == "projectedValue") && !m.mods.is_static => {
                        v.ty.clone().map(|t| (t, !v.is_let && (v.getter.is_none() || v.setter.is_some())))
                    }
                    _ => None,
                });
                let params = d.generics.params.iter().map(|p| p.name.name.clone()).collect();
                wrappers.insert(d.name.name.clone(), Wrapper { generic: d.generics.params.len(), value_init, plain_init, params, projected });
                item.attrs.retain(|a| a.name.name != "propertyWrapper");
            }
        }
    }
    if wrappers.is_empty() {
        return diags;
    }
    for u in units.iter_mut().chain(externals.iter_mut()) {
        for item in &mut u.file.items {
            let is_struct = matches!(item.kind, ItemKind::Struct(_));
            match &mut item.kind {
                ItemKind::Struct(d) | ItemKind::Class(d) => rewrite_type(d, is_struct, &wrappers, &mut diags),
                _ => {
                    if let Some(a) = wrapper_attr(&item.attrs, &wrappers) {
                        diags.push(unsupported(a));
                    }
                    if let ItemKind::Extension(x) = &item.kind {
                        for m in &x.members {
                            if let Some(a) = wrapper_attr(&m.attrs, &wrappers) {
                                diags.push(Diagnostic::error(a.span, "extensions must not contain stored properties").with_note("a property wrapper declares stored storage"));
                            }
                        }
                    }
                }
            }
        }
    }
    diags
}

fn wrapper_attr<'a>(attrs: &'a [Attribute], wrappers: &HashMap<String, Wrapper>) -> Option<&'a Attribute> {
    attrs.iter().find(|a| a.path.len() == 1 && wrappers.contains_key(&a.name.name))
}

fn unsupported(a: &Attribute) -> Diagnostic {
    Diagnostic::error(a.span, format!("property wrapper `@{}` is supported on instance properties of structs and classes", a.name.name))
}

/// A wrapped property, rewritten.
struct Wrapped {
    name: Ident,
    /// `Clamped(wrappedValue: <v>, 0...100)` for a value `v`
    wrapper: Ident,
    wrapper_ty: Type,
    args: Vec<Arg>,
    /// the property's initial value
    init: Option<Expr>,
}

impl Wrapped {
    fn storage(&self) -> String {
        format!("_{}", self.name.name)
    }
    fn make(&self, value: Option<Expr>) -> Expr {
        let sp = self.name.span;
        let mut args = vec![];
        if let Some(v) = value {
            args.push(Arg { label: Some(Ident { name: "wrappedValue".into(), span: sp }), span: v.span, value: v });
        }
        args.extend(self.args.iter().cloned());
        let callee = Expr { kind: ExprKind::Ident(self.wrapper.clone(), match &self.wrapper_ty.kind {
            TypeKind::Path(segs) => segs[0].generic_args.clone(),
            _ => vec![],
        }), span: sp };
        Expr { kind: ExprKind::Call(Box::new(callee), args), span: sp }
    }
}

fn rewrite_type(d: &mut StructDecl, is_struct: bool, wrappers: &HashMap<String, Wrapper>, diags: &mut Vec<Diagnostic>) {
    if !d.members.iter().any(|m| wrapper_attr(&m.attrs, wrappers).is_some()) {
        return;
    }
    let has_init = d.members.iter().any(|m| matches!(m.kind, ItemKind::Init(_)));
    let old = std::mem::take(&mut d.members);
    let mut wrapped: Vec<Wrapped> = vec![];
    // the stored properties in order, for the memberwise initializer: (name, type, default, wrapped index)
    let mut stored: Vec<Option<(Ident, Type, Option<Expr>, Option<usize>)>> = vec![];
    let mut memberwise = is_struct && !has_init;
    for mut m in old {
        let Some(a) = wrapper_attr(&m.attrs, wrappers).cloned() else {
            if let ItemKind::Var(v) = &m.kind
                && v.getter.is_none()
                && !m.mods.is_static
            {
                match (&v.pattern.kind, v.is_let && v.init.is_some()) {
                    (_, true) => {}
                    (PatternKind::Ident(id), false) => match v.ty.clone().or_else(|| v.init.as_ref().and_then(literal_type)) {
                        Some(t) => stored.push(Some((id.clone(), t, v.init.clone(), None))),
                        None => memberwise = false,
                    },
                    _ => memberwise = false,
                }
            }
            d.members.push(m);
            continue;
        };
        let sp = m.span;
        let ItemKind::Var(v) = &mut m.kind else {
            diags.push(Diagnostic::error(a.span, format!("`@{}` can only be applied to a property", a.name.name)));
            continue;
        };
        let PatternKind::Ident(name) = &v.pattern.kind else {
            diags.push(Diagnostic::error(v.pattern.span, "a wrapped property must be a single name"));
            continue;
        };
        if m.mods.is_static || v.is_let || v.getter.is_some() || v.will_set.is_some() || v.did_set.is_some() || m.mods.lazy.is_some() {
            diags.push(
                Diagnostic::error(a.span, format!("property wrapper `@{}` needs a stored instance `var` without observers", a.name.name))
                    .with_note("a wrapped property cannot be `static`, `let`, `lazy`, computed, or have `willSet`/`didSet`"),
            );
            continue;
        }
        let Some(ty) = v.ty.clone().or_else(|| v.init.as_ref().and_then(literal_type)) else {
            diags.push(Diagnostic::error(v.pattern.span, format!("add a type annotation to the wrapped property `{}`", name.name)));
            continue;
        };
        let info = &wrappers[&a.name.name];
        let generic_args = if info.generic == 1 { vec![ty.clone()] } else { vec![] };
        let wrapper_ty = Type { kind: TypeKind::Path(vec![PathSegment { name: a.name.clone(), generic_args }]), span: a.span };
        let w = Wrapped { name: name.clone(), wrapper: a.name.clone(), wrapper_ty: wrapper_ty.clone(), args: a.call_args.clone().unwrap_or_default(), init: v.init.take() };
        // `@W(args) var x: T` with no value: the wrapper's initializer without `wrappedValue`,
        // when it has one; otherwise an initializer (or the memberwise one) sets it
        let storage_init = match &w.init {
            Some(e) => Some(w.make(Some(e.clone()))),
            None if info.plain_init || !info.value_init => Some(w.make(None)),
            None => None,
        };
        let e = |kind: ExprKind| Expr { kind, span: sp };
        let id = |n: &str| Ident { name: n.to_string(), span: sp };
        // (nested expressions get nested spans: the lowering tells expressions apart by span)
        let storage_ref = || {
            let lo = Span::new(sp.lo, sp.lo);
            let inner = Span::new(sp.lo, sp.lo + 1);
            let this = Expr { kind: ExprKind::SelfValue, span: lo };
            let storage = Expr { kind: ExprKind::Member(Box::new(this), Ident { name: w.storage(), span: inner }), span: inner };
            e(ExprKind::Member(Box::new(storage), id("wrappedValue")))
        };
        let mut attrs = m.attrs.clone();
        attrs.retain(|x| x.name.name != a.name.name);
        let storage = Item {
            attrs: vec![],
            vis: Visibility::Private,
            mods: Modifiers::default(),
            kind: ItemKind::Var(VarDecl {
                is_let: false,
                pattern: Pattern { kind: PatternKind::Ident(id(&w.storage())), span: sp },
                ty: Some(wrapper_ty),
                init: storage_init,
                getter: None,
                setter: None,
                will_set: None,
                did_set: None,
                settable: false,
            }),
            span: sp,
        };
        let set = e(ExprKind::Assign(AssignOp::Assign, Box::new(storage_ref()), Box::new(e(ExprKind::Ident(id("newValue"), vec![])))));
        v.ty = Some(ty.clone());
        v.getter = Some(Block { stmts: vec![Stmt { kind: StmtKind::Expr(storage_ref()), span: sp }], span: sp });
        v.setter = Some(Accessor { param: None, body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(set), span: sp }], span: sp }, span: sp });
        m.attrs = attrs;
        // `$x`: the wrapper's `projectedValue` (`$` is a character of the name, as Swift spells it)
        let projected = info.projected.as_ref().map(|(pt, settable)| {
            let map: HashMap<String, Type> = info.params.iter().cloned().zip(std::iter::once(ty.clone())).collect();
            let pt = crate::lower::tyenv::subst(pt, &map, None);
            let lo = Span::new(sp.lo, sp.lo);
            let inner = Span::new(sp.lo, sp.lo + 1);
            let proj = || {
                let this = Expr { kind: ExprKind::SelfValue, span: lo };
                let storage = Expr { kind: ExprKind::Member(Box::new(this), Ident { name: w.storage(), span: inner }), span: inner };
                e(ExprKind::Member(Box::new(storage), id("projectedValue")))
            };
            let setter = settable.then(|| {
                let set = e(ExprKind::Assign(AssignOp::Assign, Box::new(proj()), Box::new(e(ExprKind::Ident(id("newValue"), vec![])))));
                Accessor { param: None, body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(set), span: sp }], span: sp }, span: sp }
            });
            Item {
                attrs: vec![],
                vis: m.vis,
                mods: Modifiers::default(),
                kind: ItemKind::Var(VarDecl {
                    is_let: false,
                    pattern: Pattern { kind: PatternKind::Ident(id(&format!("${}", w.name.name))), span: sp },
                    ty: Some(pt),
                    init: None,
                    getter: Some(Block { stmts: vec![Stmt { kind: StmtKind::Expr(proj()), span: sp }], span: sp }),
                    setter,
                    will_set: None,
                    did_set: None,
                    settable: false,
                }),
                span: sp,
            }
        });
        d.members.push(storage);
        d.members.push(m);
        d.members.extend(projected);
        // (the memberwise initializer takes the wrapped value when the wrapper is made from one)
        if info.value_init {
            stored.push(Some((w.name.clone(), ty, w.init.clone(), Some(wrapped.len()))));
        }
        wrapped.push(w);
    }
    // initializers: `self.x = v` of a wrapped property initializes its storage
    for m in &mut d.members {
        if let ItemKind::Init(i) = &mut m.kind
            && let Some(b) = &mut i.body
        {
            for s in &mut b.stmts {
                rewrite_init_assign(s, &wrapped);
            }
        }
    }
    if memberwise && stored.iter().all(Option::is_some) {
        let sp = d.name.span;
        let mut params = vec![];
        let mut stmts = vec![];
        for (name, ty, default, w) in stored.into_iter().flatten() {
            let value = Expr { kind: ExprKind::Ident(name.clone(), vec![]), span: name.span };
            let (target, value) = match w {
                Some(i) => (wrapped[i].storage(), wrapped[i].make(Some(value))),
                None => (name.name.clone(), value),
            };
            let lhs = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: sp }), Ident { name: target, span: sp }), span: sp };
            stmts.push(Stmt { kind: StmtKind::Expr(Expr { kind: ExprKind::Assign(AssignOp::Assign, Box::new(lhs), Box::new(value)), span: sp }), span: sp });
            params.push(Param { label: Some(name.clone()), name: Some(name), mode: ParamMode::Owned, ty, default, variadic: false, escaping: false, autoclosure: false, span: sp });
        }
        let init = InitDecl { failable: false, generics: Generics::default(), params, effects: Effects::default(), body: Some(Block { stmts, span: sp }), kw_span: sp, rust_base: None };
        d.members.push(Item { attrs: vec![], vis: Visibility::Default, mods: Modifiers::default(), kind: ItemKind::Init(init), span: sp });
    }
}

/// `self.x = v` / `x = v` at the top of an initializer, for a wrapped `x`: `self._x = W(wrappedValue: v, …)`.
fn rewrite_init_assign(s: &mut Stmt, wrapped: &[Wrapped]) {
    let StmtKind::Expr(e) = &mut s.kind else { return };
    let ExprKind::Assign(AssignOp::Assign, lhs, rhs) = &mut e.kind else { return };
    let name = match &lhs.kind {
        ExprKind::Member(b, n) if matches!(b.kind, ExprKind::SelfValue) => n.name.clone(),
        ExprKind::Ident(n, g) if g.is_empty() => n.name.clone(),
        _ => return,
    };
    // (one with an initial value is set through its setter, as in Swift)
    let Some(w) = wrapped.iter().find(|w| w.name.name == name && w.init.is_none()) else { return };
    let sp = lhs.span;
    *lhs = Box::new(Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: sp }), Ident { name: w.storage(), span: sp }), span: sp });
    let v = std::mem::replace(&mut **rhs, Expr { kind: ExprKind::Nil, span: sp });
    **rhs = w.make(Some(v));
}

fn literal_type(e: &Expr) -> Option<Type> {
    let path = |n: &str| Some(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n.to_string(), span: e.span }, generic_args: vec![] }]), span: e.span });
    match &e.kind {
        ExprKind::Int(_) => path("Int"),
        ExprKind::Float(_) => path("Double"),
        ExprKind::Str(_) => path("String"),
        ExprKind::Bool(_) => path("Bool"),
        _ => None,
    }
}
