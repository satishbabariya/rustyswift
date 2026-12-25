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
//!
//! Wrappers compose: `@A @B var x: Int` stores an `A<B<Int>>` made by
//! `A(wrappedValue: B(wrappedValue: v))`; `x` is `_x.wrappedValue.wrappedValue` and `$x` is the
//! outer wrapper's `projectedValue`.
//!
//! A wrapped local variable, global variable or `static` property has no computed property to
//! become: its declaration declares the storage (`var _x = Clamped(wrappedValue: 5, 0...10)`;
//! a `static var _x`, initialized lazily like every static), and every use of the name in its
//! scope is rewritten: `x` is `_x.wrappedValue` (so `x += 1` and `&x` go through the wrapper's
//! setter, like a property's), `$x` is `_x.projectedValue`, and `T.x` / `Self.x` are
//! `T._x.wrappedValue`. A closure that uses `x` captures the storage, as in Swift. The rewrite
//! knows Swift's scopes: a binding of the same name (a `let x`, a parameter, `if let x`, a
//! pattern) hides the wrapped variable, and so does a member of that name inside a type.
//! A local declared without a value, `@Box var y: Int`, is initialized by its first assignment
//! (`y = 3` is `_y = Box(wrappedValue: 3)`).

use crate::fx::{HashMap, HashSet};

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
    /// `var projectedValue: P`: its type (when it is spelled or a literal gives it) and whether
    /// it has a setter
    projected: Option<(Option<Type>, bool)>,
    /// its initializers' parameters: (label, can be left out)
    signatures: Vec<Vec<(Option<String>, bool)>>,
}

type Wrappers = HashMap<String, Wrapper>;

/// Whether a call with these argument labels matches the parameters.
fn matches(params: &[(Option<String>, bool)], labels: &[Option<String>]) -> bool {
    let mut args = labels.iter().peekable();
    for (label, optional) in params {
        match args.peek() {
            Some(l) if *l == label => {
                args.next();
            }
            _ if *optional => {}
            _ => return false,
        }
    }
    args.next().is_none()
}

/// Swift's words for a wrapper's initializer that does not match its arguments (`bare`: the
/// attribute has no argument list, `@W`).
fn mismatch(wrapper: &str, bare: bool, sigs: &[Vec<(Option<String>, bool)>], labels: &[Option<String>]) -> Option<String> {
    if sigs.is_empty() || sigs.iter().any(|p| matches(p, labels)) {
        return None;
    }
    let value = Some("wrappedValue".to_string());
    let call_value = labels.first() == Some(&value);
    if !call_value {
        let mut with = vec![value.clone()];
        with.extend(labels.iter().cloned());
        if sigs.iter().any(|p| matches(p, &with)) {
            return Some("missing argument for parameter 'wrappedValue' in call".into());
        }
    }
    // the closest initializer: the one taking (or not) a `wrappedValue` as the call does
    let takes_value = |p: &Vec<(Option<String>, bool)>| p.first().is_some_and(|(l, _)| *l == value);
    let p = sigs.iter().find(|p| takes_value(p) == call_value).unwrap_or(&sigs[0]);
    if p.is_empty() {
        return Some("argument passed to call that takes no arguments".into());
    }
    let spell = |ls: &mut dyn Iterator<Item = &Option<String>>| ls.map(|l| format!("{}:", l.as_deref().unwrap_or("_"))).collect::<String>();
    if p.len() == labels.len() {
        return Some(format!(
            "incorrect argument label in call (have '{}', expected '{}')",
            spell(&mut labels.iter()),
            spell(&mut p.iter().map(|(l, _)| l))
        ));
    }
    let mut k = 0;
    for (i, (label, optional)) in p.iter().enumerate() {
        if labels.get(k) == Some(label) {
            k += 1;
        } else if !*optional {
            return Some(match label {
                Some(l) if bare => {
                    let all: Vec<String> = p.iter().filter(|(_, o)| !o).filter_map(|(l, _)| l.as_ref().map(|l| format!("'{l}'"))).collect();
                    format!("missing argument for parameter '{l}' in property wrapper initializer; add {} arguments in '@{wrapper}(...)'", all.join(" and "))
                }
                Some(l) => format!("missing argument for parameter '{l}' in call"),
                None => format!("missing argument for parameter #{} in call", i + 1),
            });
        }
    }
    Some(match labels.get(k) {
        Some(Some(l)) => format!("extra argument '{l}' in call"),
        _ => "extra argument in call".into(),
    })
}

pub fn desugar(units: &mut [Unit], externals: &mut [Unit]) -> Vec<Diagnostic> {
    let mut diags = vec![];
    let mut wrappers: Wrappers = HashMap::default();
    // the initializers extensions declare, by type
    let mut ext_inits: HashMap<String, Vec<InitDecl>> = HashMap::default();
    for u in units.iter().chain(externals.iter()) {
        for item in &u.file.items {
            if let ItemKind::Extension(x) = &item.kind
                && let TypeKind::Path(segs) = &x.ty.kind
                && let Some(last) = segs.last()
            {
                for m in &x.members {
                    if let ItemKind::Init(i) = &m.kind {
                        ext_inits.entry(last.name.name.clone()).or_default().push(i.clone());
                    }
                }
            }
        }
    }
    for u in units.iter_mut().chain(externals.iter_mut()) {
        for item in &mut u.file.items {
            if let ItemKind::Struct(d) | ItemKind::Class(d) = &item.kind
                && item.attrs.iter().any(|a| a.name.name == "propertyWrapper")
            {
                let mut inits: Vec<&InitDecl> = d.members.iter().filter_map(|m| if let ItemKind::Init(i) = &m.kind { Some(i) } else { None }).collect();
                inits.extend(ext_inits.get(&d.name.name).into_iter().flatten());
                let signatures = inits.iter().map(|i| i.params.iter().map(|p| (p.label.as_ref().map(|l| l.name.clone()), p.default.is_some() || p.variadic)).collect()).collect();
                let takes_value = |i: &&InitDecl| i.params.first().and_then(|p| p.label.as_ref()).is_some_and(|l| l.name == "wrappedValue");
                let value_init = inits.is_empty() || inits.iter().any(takes_value);
                let plain_init = inits.iter().any(|i| !takes_value(i));
                let member_var = |name: &str| {
                    d.members.iter().find_map(|m| match &m.kind {
                        ItemKind::Var(v) if matches!(&v.pattern.kind, PatternKind::Ident(id) if id.name == name) && !m.mods.is_static => Some(v),
                        _ => None,
                    })
                };
                if member_var("wrappedValue").is_none() {
                    diags.push(Diagnostic::error(
                        d.name.span,
                        format!("property wrapper type '{}' does not contain a non-static property named 'wrappedValue'", d.name.name),
                    ));
                }
                let projected = member_var("projectedValue").map(|v| (v.ty.clone().or_else(|| v.init.as_ref().and_then(literal_type)), !v.is_let && (v.getter.is_none() || v.setter.is_some())));
                let params = d.generics.params.iter().map(|p| p.name.name.clone()).collect();
                wrappers.insert(d.name.name.clone(), Wrapper { generic: d.generics.params.len(), value_init, plain_init, params, projected, signatures });
                item.attrs.retain(|a| a.name.name != "propertyWrapper");
            }
        }
    }
    if wrappers.is_empty() {
        return diags;
    }
    let n_units = units.len();
    // the declarations: types' wrapped properties, and wrapped globals
    let mut statics: HashMap<(String, String), Ref> = HashMap::default();
    // (unit, name, reference, file-private)
    let mut globals: Vec<(usize, String, Ref, bool)> = vec![];
    for (ui, u) in units.iter_mut().chain(externals.iter_mut()).enumerate() {
        for item in &mut u.file.items {
            match &mut item.kind {
                ItemKind::Struct(d) => {
                    let name = d.name.clone();
                    rewrite_type(&name, &mut d.members, Owner::Struct, &wrappers, &mut statics, &mut diags);
                }
                ItemKind::Class(d) => {
                    let name = d.name.clone();
                    rewrite_type(&name, &mut d.members, Owner::Class, &wrappers, &mut statics, &mut diags);
                }
                ItemKind::Enum(d) => {
                    let name = d.name.clone();
                    rewrite_type(&name, &mut d.members, Owner::Enum, &wrappers, &mut statics, &mut diags);
                }
                ItemKind::Extension(x) => {
                    let name = match &x.ty.kind {
                        TypeKind::Path(segs) => segs.last().map(|s| s.name.clone()),
                        _ => None,
                    };
                    let name = name.unwrap_or(Ident { name: String::new(), span: x.ty.span });
                    rewrite_type(&name, &mut x.members, Owner::Extension, &wrappers, &mut statics, &mut diags);
                }
                ItemKind::Protocol(p) => {
                    for m in &mut p.members {
                        if let Some(a) = wrapper_attr(&m.attrs, &wrappers) {
                            let name = match &m.kind {
                                ItemKind::Var(v) => binding_name(&v.pattern).unwrap_or_default(),
                                _ => String::new(),
                            };
                            diags.push(Diagnostic::error(a.span, format!("property '{name}' declared inside a protocol cannot have a wrapper")));
                            m.attrs.retain(|a| !wrappers.contains_key(&a.name.name));
                        }
                    }
                }
                ItemKind::Var(_) if wrapper_attr(&item.attrs, &wrappers).is_some() => {
                    let private = matches!(item.vis, Visibility::Private | Visibility::FilePrivate);
                    if let Some(d) = declare(item, Where::Global, &wrappers, &mut diags) {
                        let proj = d.projected.then(|| d.reference(true));
                        globals.push((ui, d.name.clone(), d.reference(false), private));
                        if let Some(p) = proj {
                            globals.push((ui, format!("${}", d.name), p, private));
                        }
                    }
                }
                // a library's wrapped global, in its interface: `public var _dial: Clamped`
                ItemKind::Var(v)
                    if ui >= n_units
                        && v.init.is_none()
                        && let Some(n) = binding_name(&v.pattern)
                        && let Some(name) = n.strip_prefix('_')
                        && let Some((depth, projected)) = v.ty.as_ref().and_then(|t| wrapped_depth(t, &wrappers)) =>
                {
                    let r = Ref { storage: n.clone(), depth, projected: false, owner: None };
                    globals.push((ui, name.to_string(), r, false));
                    if projected {
                        globals.push((ui, format!("${name}"), Ref { storage: n.clone(), depth, projected: true, owner: None }, false));
                    }
                }
                _ => {
                    if let Some(a) = wrapper_attr(&item.attrs, &wrappers) {
                        diags.push(not_a_property(a));
                        item.attrs.retain(|a| !wrappers.contains_key(&a.name.name));
                    }
                }
            }
        }
    }
    // the uses: locals are declared (and their uses rewritten) while walking the bodies
    let all: Vec<&Unit> = units.iter().chain(externals.iter()).collect();
    let mut members: HashMap<String, HashSet<String>> = HashMap::default();
    let mut supers: HashMap<String, String> = HashMap::default();
    let classes: HashSet<&str> = all.iter().flat_map(|u| u.file.items.iter()).filter_map(|it| if let ItemKind::Class(d) = &it.kind { Some(d.name.name.as_str()) } else { None }).collect();
    for u in &all {
        for it in &u.file.items {
            if let ItemKind::Class(d) = &it.kind
                && let Some(Type { kind: TypeKind::Path(segs), .. }) = d.inherits.first()
                && let [s] = segs.as_slice()
                && classes.contains(s.name.name.as_str())
            {
                supers.insert(d.name.name.clone(), s.name.name.clone());
            }
        }
    }
    for (k, v) in crate::file_private::members_by_type(all.iter().copied()) {
        members.entry(k).or_default().extend(v);
    }
    let static_names: Vec<&str> = statics.keys().map(|(_, n)| n.trim_start_matches('$')).collect();
    let wrapper_names: Vec<String> = wrappers.keys().map(|w| format!("@{w}")).collect();
    for (ui, u) in units.iter_mut().chain(externals.iter_mut()).enumerate() {
        let mut names: HashMap<String, Ref> = HashMap::default();
        for (gu, n, r, private) in &globals {
            // a library's globals are visible to the program; a file-private one only in its file
            if *gu == ui || (!*private && (*gu >= n_units || ui < n_units)) {
                names.insert(n.clone(), r.clone());
            }
        }
        let src = u.src.as_str();
        let used = |n: &str| src.contains(n.trim_start_matches('$'));
        if !wrapper_names.iter().any(|w| src.contains(w.as_str())) && !names.keys().any(|n| used(n)) && !static_names.iter().any(|n| used(n)) {
            continue;
        }
        let mut r = Rewriter { names, statics: &statics, members: &members, supers: &supers, wrappers: &wrappers, self_ty: vec![], diags: &mut diags };
        for it in &mut u.file.items {
            r.top_item(it);
        }
    }
    diags
}

/// The number of wrappers a storage type nests (`A<B<Int>>`: 2) and whether the outer one has
/// a `projectedValue`.
fn wrapped_depth(t: &Type, wrappers: &Wrappers) -> Option<(usize, bool)> {
    let TypeKind::Path(segs) = &t.kind else { return None };
    let [seg] = segs.as_slice() else { return None };
    let info = wrappers.get(&seg.name.name)?;
    let inner = match (info.generic, seg.generic_args.first()) {
        (1, Some(a)) => wrapped_depth(a, wrappers).map_or(0, |(d, _)| d),
        _ => 0,
    };
    Some((inner + 1, info.projected.is_some()))
}

fn wrapper_attr<'a>(attrs: &'a [Attribute], wrappers: &Wrappers) -> Option<&'a Attribute> {
    attrs.iter().find(|a| a.path.len() == 1 && wrappers.contains_key(&a.name.name))
}

fn not_a_property(a: &Attribute) -> Diagnostic {
    Diagnostic::error(a.span, format!("`@{}` can only be applied to a property", a.name.name))
}

fn binding_name(p: &Pattern) -> Option<String> {
    match &p.kind {
        PatternKind::Ident(id) => Some(id.name.clone()),
        PatternKind::Typed(p, _) => binding_name(p),
        _ => None,
    }
}

/// One wrapper of a wrapped variable (`@Clamped(0...10)`).
#[derive(Clone)]
struct Layer {
    name: Ident,
    args: Vec<Arg>,
    /// the wrapper type (`Clamped`, `Logged<Int>`), when it is known
    ty: Option<Type>,
    span: Span,
    /// written with an argument list (`@W(…)`)
    parens: bool,
}

/// A variable's wrappers, outermost first.
#[derive(Clone)]
struct Chain {
    layers: Vec<Layer>,
}

impl Chain {
    /// The wrappers of `attrs` around a value of type `value_ty` (when it is known).
    fn new(attrs: &[Attribute], value_ty: Option<&Type>, wrappers: &Wrappers) -> Chain {
        let attrs: Vec<&Attribute> = attrs.iter().filter(|a| a.path.len() == 1 && wrappers.contains_key(&a.name.name)).collect();
        let mut inner = value_ty.cloned();
        let mut layers = vec![];
        for a in attrs.iter().rev() {
            let info = &wrappers[&a.name.name];
            let generic_args = match info.generic {
                0 => Some(vec![]),
                1 => inner.clone().map(|t| vec![t]),
                _ => None,
            };
            let ty = generic_args.map(|g| Type { kind: TypeKind::Path(vec![PathSegment { name: a.name.clone(), generic_args: g }]), span: a.span });
            layers.push(Layer { name: a.name.clone(), args: a.call_args.clone().unwrap_or_default(), ty: ty.clone(), span: a.span, parens: a.call_args.is_some() });
            inner = ty;
        }
        layers.reverse();
        Chain { layers }
    }

    fn storage_ty(&self) -> Option<Type> {
        self.layers[0].ty.clone()
    }

    /// The type the outer wrapper wraps (for its `projectedValue`'s type).
    fn outer_value_ty(&self, value_ty: &Type) -> Option<Type> {
        match self.layers.get(1) {
            Some(l) => l.ty.clone(),
            None => Some(value_ty.clone()),
        }
    }

    /// `A(wrappedValue: B(wrappedValue: <v>, …), …)`; without a value, the innermost wrapper is
    /// made by its initializer that takes none (`B(…)`).
    fn make(&self, value: Option<Expr>) -> Expr {
        let mut cur = value;
        for l in self.layers.iter().rev() {
            let sp = l.span;
            let mut args = vec![];
            if let Some(v) = cur {
                args.push(Arg { label: Some(Ident { name: "wrappedValue".into(), span: v.span }), span: v.span, value: v });
            }
            args.extend(l.args.iter().cloned());
            let generic_args = match &l.ty {
                Some(Type { kind: TypeKind::Path(segs), .. }) => segs[0].generic_args.clone(),
                _ => vec![],
            };
            let callee = Expr { kind: ExprKind::Ident(l.name.clone(), generic_args), span: sp };
            cur = Some(Expr { kind: ExprKind::Call(Box::new(callee), args), span: sp });
        }
        cur.expect("a wrapper")
    }

    /// Swift's errors for wrappers whose initializers do not take these arguments (`has_value`:
    /// the innermost wrapper is made from a value).
    fn check(&self, has_value: bool, wrappers: &Wrappers, diags: &mut Vec<Diagnostic>) -> bool {
        let mut ok = true;
        for (i, l) in self.layers.iter().enumerate() {
            let mut labels = vec![];
            if has_value || i + 1 < self.layers.len() {
                labels.push(Some("wrappedValue".to_string()));
            }
            labels.extend(l.args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())));
            if let Some(m) = mismatch(&l.name.name, !l.parens, &wrappers[&l.name.name].signatures, &labels) {
                diags.push(Diagnostic::error(l.span, m));
                ok = false;
            }
        }
        ok
    }

    /// The innermost wrapper is made without a value: it has an initializer that takes none (or
    /// it is given arguments, as Swift calls it then).
    fn makes_without_value(&self, wrappers: &Wrappers) -> bool {
        let l = self.layers.last().expect("a wrapper");
        let info = &wrappers[&l.name.name];
        info.plain_init || !info.value_init || !l.args.is_empty()
    }
}

/// What a use of a wrapped variable's name becomes: its storage's `wrappedValue` (once per
/// wrapper) or its `projectedValue`.
#[derive(Clone)]
struct Ref {
    /// the storage's name (`_x`)
    storage: String,
    depth: usize,
    projected: bool,
    /// a static property's type, which a bare name is qualified with (`Base._x`: a subclass's
    /// static methods name it bare too)
    owner: Option<String>,
}

impl Ref {
    /// The expression for a use at `sp`, the storage qualified by `q` (`T._x`) or bare.
    /// (Nested expressions get distinct spans: the lowering tells expressions apart by span.)
    /// (The storage's name gets the span of the name written, `name_sp`, so an editor's
    /// go-to-definition finds the variable's declaration; the members' names get empty spans.)
    fn expr(&self, q: Option<Expr>, sp: Span, name_sp: Span) -> Expr {
        let n = if self.projected { 1 } else { self.depth };
        let spans = inner_spans(sp, n + 1);
        let s0 = spans[0];
        let storage = Ident { name: self.storage.clone(), span: name_sp };
        let q = q.or_else(|| self.owner.as_ref().map(|o| Expr { kind: ExprKind::Ident(Ident { name: o.clone(), span: spans[n] }, vec![]), span: spans[n] }));
        let mut cur = match q {
            None => Expr { kind: ExprKind::Ident(storage, vec![]), span: s0 },
            Some(q) => Expr { kind: ExprKind::Member(Box::new(q), storage), span: s0 },
        };
        let member = if self.projected { "projectedValue" } else { "wrappedValue" };
        for i in 0..n {
            let span = if i + 1 == n { sp } else { spans[i + 1] };
            cur = Expr { kind: ExprKind::Member(Box::new(cur), Ident { name: member.into(), span: sp.shrink_to_hi() }), span };
        }
        cur
    }
}

/// `n` spans for the parts of an expression written at `sp`, distinct from `sp` and (as far as
/// the name is long enough) from each other.
fn inner_spans(sp: Span, n: usize) -> Vec<Span> {
    let mut out = vec![Span::new(sp.lo, sp.lo), Span::new(sp.hi, sp.hi)];
    for j in 1..sp.hi.saturating_sub(sp.lo) {
        out.push(Span::new(sp.lo, sp.lo + j));
        out.push(Span::new(sp.lo + j, sp.hi));
    }
    while out.len() < n {
        out.push(Span::new(sp.lo, sp.lo));
    }
    out
}

enum Where {
    Local,
    Global,
    Static,
}

/// A wrapped variable, declared.
struct Declared {
    name: String,
    depth: usize,
    projected: bool,
    /// a local declared without a value: initialized by its first assignment
    deferred: Option<Chain>,
}

impl Declared {
    fn reference(&self, projected: bool) -> Ref {
        Ref { storage: format!("_{}", self.name), depth: self.depth, projected, owner: None }
    }
}

/// The errors of a wrapper on `item` that is not a single stored `var` without observers.
fn check_var(item: &Item, a: &Attribute, diags: &mut Vec<Diagnostic>) -> bool {
    let ItemKind::Var(v) = &item.kind else {
        diags.push(not_a_property(a));
        return false;
    };
    let name = binding_name(&v.pattern);
    let d = if v.is_let {
        Diagnostic::error(a.span, "property wrapper can only be applied to a 'var'")
    } else if v.getter.is_some() {
        Diagnostic::error(a.span, "property wrapper cannot be applied to a computed property")
    } else if let Some(n) = &name
        && item.mods.lazy.is_some()
    {
        Diagnostic::error(v.pattern.span, format!("property '{n}' with a wrapper cannot also be lazy"))
    } else if name.is_none() {
        Diagnostic::error(a.span, "property wrapper can only apply to a single variable")
    } else if v.will_set.is_some() || v.did_set.is_some() {
        Diagnostic::error(a.span, format!("`willSet`/`didSet` on a property with wrapper `@{}` are not supported", a.name.name))
            .with_note("set the wrapped value in a method, or observe changes in the wrapper's `wrappedValue` setter")
    } else if item.mods.ownership.is_some() {
        Diagnostic::error(a.span, "a property with a wrapper cannot be `weak` or `unowned`")
    } else {
        return true;
    };
    diags.push(d);
    false
}

/// `@W var x = v` (a local, a global or a `static` property) → the storage `var _x = W(wrappedValue: v)`.
fn declare(item: &mut Item, at: Where, wrappers: &Wrappers, diags: &mut Vec<Diagnostic>) -> Option<Declared> {
    let a = wrapper_attr(&item.attrs, wrappers).cloned()?;
    let ok = check_var(item, &a, diags);
    let attrs = item.attrs.clone();
    item.attrs.retain(|a| !(a.path.len() == 1 && wrappers.contains_key(&a.name.name)));
    if !ok {
        return None;
    }
    let ItemKind::Var(v) = &mut item.kind else { return None };
    let (name, ty) = match &v.pattern.kind {
        PatternKind::Ident(id) => (id.clone(), v.ty.clone()),
        PatternKind::Typed(p, t) => match &p.kind {
            PatternKind::Ident(id) => (id.clone(), Some(t.clone())),
            _ => return None,
        },
        _ => return None,
    };
    // (a global's or static's type is spelled out when it can be: literals give it)
    let value_ty = ty.clone().or_else(|| if matches!(at, Where::Local) { None } else { v.init.as_ref().and_then(literal_type) });
    let chain = Chain::new(&attrs, value_ty.as_ref(), wrappers);
    let outer = &wrappers[&chain.layers[0].name.name];
    let has_value = v.init.is_some() || (matches!(at, Where::Local) && !chain.makes_without_value(wrappers));
    if !chain.check(has_value, wrappers, diags) {
        return None;
    }
    let mut deferred = None;
    let init = match v.init.take() {
        Some(e) => Some(chain.make(Some(e))),
        None if matches!(at, Where::Local) && !chain.makes_without_value(wrappers) => {
            if chain.storage_ty().is_none() {
                diags.push(Diagnostic::error(name.span, format!("type annotation missing in pattern: add one to the wrapped variable `{}`", name.name)));
                return None;
            }
            deferred = Some(chain.clone());
            None
        }
        None => Some(chain.make(None)),
    };
    let storage = Ident { name: format!("_{}", name.name), span: name.span };
    *v = VarDecl {
        is_let: false,
        pattern: Pattern { kind: PatternKind::Ident(storage), span: v.pattern.span },
        ty: chain.storage_ty(),
        init,
        getter: None,
        setter: None,
        will_set: None,
        did_set: None,
        settable: false,
    };
    Some(Declared { name: name.name, depth: chain.layers.len(), projected: outer.projected.is_some(), deferred })
}

#[derive(Clone, Copy, PartialEq)]
enum Owner {
    Struct,
    Class,
    Enum,
    Extension,
}

/// A wrapped instance property, rewritten.
struct Wrapped {
    name: Ident,
    chain: Chain,
    /// the property's initial value
    init: Option<Expr>,
}

impl Wrapped {
    fn storage(&self) -> String {
        format!("_{}", self.name.name)
    }
    fn make(&self, value: Option<Expr>) -> Expr {
        self.chain.make(value)
    }
}

fn rewrite_type(ty: &Ident, members: &mut Vec<Item>, owner: Owner, wrappers: &Wrappers, statics: &mut HashMap<(String, String), Ref>, diags: &mut Vec<Diagnostic>) {
    if !members.iter().any(|m| wrapper_attr(&m.attrs, wrappers).is_some()) {
        return;
    }
    let ty_name = ty.name.as_str();
    let is_struct = owner == Owner::Struct;
    let has_init = members.iter().any(|m| matches!(m.kind, ItemKind::Init(_)));
    let old = std::mem::take(members);
    let mut wrapped: Vec<Wrapped> = vec![];
    // the stored properties in order, for the memberwise initializer: (name, type, default, wrapped index)
    let mut stored: Vec<Option<(Ident, Type, Option<Expr>, Option<usize>)>> = vec![];
    let mut memberwise = is_struct && !has_init;
    for mut m in old {
        let Some(a) = wrapper_attr(&m.attrs, wrappers).cloned() else {
            // (a `lazy var` is computed on first read: the memberwise initializer leaves it
            // out, as it does without wrappers)
            if let ItemKind::Var(v) = &m.kind
                && v.getter.is_none()
                && !m.mods.is_static
                && m.mods.lazy.is_none()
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
            members.push(m);
            continue;
        };
        // `@W static var x`: a static storage property, its uses rewritten
        if m.mods.is_static {
            if let Some(d) = declare(&mut m, Where::Static, wrappers, diags) {
                if d.projected {
                    statics.insert((ty_name.to_string(), format!("${}", d.name)), d.reference(true));
                }
                statics.insert((ty_name.to_string(), d.name.clone()), d.reference(false));
            }
            members.push(m);
            continue;
        }
        if !check_var(&m, &a, diags) {
            m.attrs.retain(|a| !wrappers.contains_key(&a.name.name));
            members.push(m);
            continue;
        }
        if matches!(owner, Owner::Enum | Owner::Extension) {
            let what = if owner == Owner::Enum { "enums" } else { "extensions" };
            diags.push(Diagnostic::error(a.span, format!("{what} must not contain stored properties")).with_note("a property wrapper declares stored storage"));
            continue;
        }
        let sp = m.span;
        let ItemKind::Var(v) = &mut m.kind else { continue };
        let PatternKind::Ident(name) = &v.pattern.kind else { continue };
        let Some(ty) = v.ty.clone().or_else(|| v.init.as_ref().and_then(literal_type)) else {
            diags.push(Diagnostic::error(v.pattern.span, format!("add a type annotation to the wrapped property `{}`", name.name)));
            continue;
        };
        let chain = Chain::new(&m.attrs, Some(&ty), wrappers);
        let info = &wrappers[&a.name.name];
        let Some(wrapper_ty) = chain.storage_ty() else {
            diags.push(Diagnostic::error(a.span, format!("property wrapper `@{}` needs one generic parameter, the wrapped value's type", a.name.name)));
            continue;
        };
        let depth = chain.layers.len();
        let w = Wrapped { name: name.clone(), chain, init: v.init.take() };
        // `@W(args) var x: T` with no value: the wrapper's initializer without `wrappedValue`,
        // when it has one; otherwise an initializer (or the memberwise one) sets it
        let inner = &wrappers[&w.chain.layers[depth - 1].name.name];
        let from_value = w.init.is_some() || !(inner.plain_init || !inner.value_init);
        if !w.chain.check(from_value, wrappers, diags) {
            continue;
        }
        let storage_init = match &w.init {
            Some(e) => Some(w.make(Some(e.clone()))),
            None if !from_value => Some(w.make(None)),
            None => None,
        };
        let e = |kind: ExprKind| Expr { kind, span: sp };
        let id = |n: &str| Ident { name: n.to_string(), span: sp };
        // (nested expressions get nested spans: the lowering tells expressions apart by span)
        let this_storage = || {
            let lo = Span::new(sp.lo, sp.lo);
            let inner = Span::new(sp.lo, sp.lo + 1);
            let this = Expr { kind: ExprKind::SelfValue, span: lo };
            Expr { kind: ExprKind::Member(Box::new(this), Ident { name: w.storage(), span: inner }), span: inner }
        };
        let storage_ref = || {
            let mut cur = this_storage();
            for i in 0..depth {
                let span = if i + 1 == depth { sp } else { Span::new(sp.lo + 1 + i as u32, sp.lo + 2 + i as u32) };
                cur = Expr { kind: ExprKind::Member(Box::new(cur), Ident { name: "wrappedValue".into(), span }), span };
            }
            cur
        };
        let mut attrs = m.attrs.clone();
        attrs.retain(|x| !(x.path.len() == 1 && wrappers.contains_key(&x.name.name)));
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
        // `$x`: the outer wrapper's `projectedValue` (`$` is a character of the name, as Swift spells it)
        let projected = info.projected.as_ref().and_then(|(pt, settable)| {
            let pt = pt.as_ref()?;
            let map: HashMap<String, Type> = info.params.iter().cloned().zip(w.chain.outer_value_ty(&ty)).collect();
            let pt = crate::lower::tyenv::subst(pt, &map, None);
            let proj = || e(ExprKind::Member(Box::new(this_storage()), id("projectedValue")));
            let setter = settable.then(|| {
                let set = e(ExprKind::Assign(AssignOp::Assign, Box::new(proj()), Box::new(e(ExprKind::Ident(id("newValue"), vec![])))));
                Accessor { param: None, body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(set), span: sp }], span: sp }, span: sp }
            });
            Some(Item {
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
            })
        });
        members.push(storage);
        members.push(m);
        members.extend(projected);
        // (the memberwise initializer takes the wrapped value when the wrapper is made from one)
        if inner.value_init {
            stored.push(Some((w.name.clone(), ty, w.init.clone(), Some(wrapped.len()))));
        }
        wrapped.push(w);
    }
    // initializers: `self.x = v` of a wrapped property initializes its storage
    for m in members.iter_mut() {
        if let ItemKind::Init(i) = &mut m.kind
            && let Some(b) = &mut i.body
        {
            for s in &mut b.stmts {
                rewrite_init_assign(s, &wrapped);
            }
        }
    }
    if memberwise && !wrapped.is_empty() && stored.iter().all(Option::is_some) {
        let sp = ty.span;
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
            params.push(Param { label: Some(name.clone()), name: Some(name), mode: ParamMode::Owned, ty, default, variadic: false, escaping: false, autoclosure: false, builder: None, isolated: false, sending: false, span: sp });
        }
        let init = InitDecl { failable: false, generics: Generics::default(), params, effects: Effects::default(), body: Some(Block { stmts, span: sp }), kw_span: sp, rust_base: None };
        members.push(Item { attrs: vec![], vis: Visibility::Default, mods: Modifiers::default(), kind: ItemKind::Init(init), span: sp });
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
    **lhs = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: sp }), Ident { name: w.storage(), span: sp }), span: sp };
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

/// Whether `s` names `name` anywhere (conservatively: as any identifier).
fn mentions<T: std::fmt::Debug>(s: &T, name: &str) -> bool {
    format!("{s:?}").contains(&format!("name: {name:?}"))
}

/// Rewrites the uses of wrapped variables, and declares wrapped locals, in Swift's scopes.
struct Rewriter<'a> {
    /// the wrapped variables (`x`) and projections (`$x`) a bare name means here
    names: HashMap<String, Ref>,
    /// (type, name) → its wrapped `static` property
    statics: &'a HashMap<(String, String), Ref>,
    members: &'a HashMap<String, HashSet<String>>,
    /// class → superclass
    supers: &'a HashMap<String, String>,
    wrappers: &'a Wrappers,
    /// the types whose bodies are being walked, innermost last
    self_ty: Vec<Option<String>>,
    diags: &'a mut Vec<Diagnostic>,
}

impl Rewriter<'_> {
    fn top_item(&mut self, it: &mut Item) {
        let saved = self.names.clone();
        self.item(it);
        self.names = saved;
    }

    fn hide(&mut self, n: &str) {
        self.names.remove(n);
    }

    fn item(&mut self, it: &mut Item) {
        match &mut it.kind {
            ItemKind::Import(_) | ItemKind::TypeAlias(_) | ItemKind::AssociatedType(_) => {}
            ItemKind::Func(f) => self.function(&mut f.params, f.body.as_mut()),
            ItemKind::Init(f) => self.function(&mut f.params, f.body.as_mut()),
            ItemKind::Subscript(s) => {
                let saved = self.names.clone();
                self.params(&mut s.params);
                if let Some(b) = &mut s.getter {
                    self.block(b);
                }
                if let Some(a) = &mut s.setter {
                    self.accessor(a, "newValue");
                }
                self.names = saved;
            }
            ItemKind::Var(v) => {
                if let Some(e) = &mut v.init {
                    self.expr(e);
                }
                if let Some(b) = &mut v.getter {
                    self.block(b);
                }
                if let Some(a) = &mut v.setter {
                    self.accessor(a, "newValue");
                }
                if let Some(a) = &mut v.will_set {
                    self.accessor(a, "newValue");
                }
                if let Some(a) = &mut v.did_set {
                    self.accessor(a, "oldValue");
                }
            }
            ItemKind::Struct(s) | ItemKind::Class(s) => {
                let ty = s.name.name.clone();
                self.type_body(Some(ty), &mut s.members);
            }
            ItemKind::Enum(e) => {
                let ty = e.name.name.clone();
                for c in &mut e.cases {
                    if let Some(v) = &mut c.raw_value {
                        self.expr(v);
                    }
                }
                self.type_body(Some(ty), &mut e.members);
            }
            ItemKind::Protocol(p) => {
                let ty = p.name.name.clone();
                self.type_body(Some(ty), &mut p.members);
            }
            ItemKind::Extension(x) => {
                let ty = match &x.ty.kind {
                    TypeKind::Path(segs) => segs.last().map(|s| s.name.name.clone()),
                    _ => None,
                };
                self.type_body(ty, &mut x.members);
            }
            ItemKind::Stmt(s) => self.stmt(s),
            ItemKind::Deinit(b) => self.block(b),
        }
    }

    fn function(&mut self, params: &mut [Param], body: Option<&mut Block>) {
        let saved = self.names.clone();
        self.params(params);
        if let Some(b) = body {
            self.block(b);
        }
        self.names = saved;
    }

    /// (the parameters' names hide the wrapped variables of those names)
    fn params(&mut self, ps: &mut [Param]) {
        for p in ps.iter_mut() {
            if let Some(d) = &mut p.default {
                self.expr(d);
            }
        }
        for p in ps {
            if let Some(n) = &p.name {
                self.hide(&n.name.clone());
            }
        }
    }

    fn accessor(&mut self, a: &mut Accessor, implicit: &str) {
        let saved = self.names.clone();
        let p = a.param.as_ref().map_or(implicit.to_string(), |p| p.name.clone());
        self.hide(&p);
        self.block(&mut a.body);
        self.names = saved;
    }

    /// A type's members: its own member names (and its superclasses') mean members, and its
    /// wrapped statics (and its superclasses') can be named bare.
    fn type_body(&mut self, ty: Option<String>, members: &mut [Item]) {
        let saved = self.names.clone();
        let mut t = ty.clone();
        let mut seen = HashSet::default();
        while let Some(c) = t {
            if let Some(ms) = self.members.get(&c) {
                for m in ms {
                    self.names.remove(m);
                    self.names.remove(&format!("${m}"));
                }
            }
            for ((owner, n), r) in self.statics {
                if *owner == c && seen.insert(n.clone()) {
                    self.names.insert(n.clone(), Ref { owner: Some(c.clone()), ..r.clone() });
                }
            }
            t = self.supers.get(&c).cloned();
        }
        self.self_ty.push(ty);
        for m in members {
            self.item(m);
        }
        self.self_ty.pop();
        self.names = saved;
    }

    fn block(&mut self, b: &mut Block) {
        let saved = self.names.clone();
        self.stmts(&mut b.stmts);
        self.names = saved;
    }

    /// A block's statements: a declaration's names hide the wrapped variables of those names
    /// from the statements that follow it.
    fn stmts(&mut self, stmts: &mut [Stmt]) {
        for i in 0..stmts.len() {
            let (head, rest) = stmts.split_at_mut(i + 1);
            let s = &mut head[i];
            if let StmtKind::Item(it) = &mut s.kind
                && let ItemKind::Var(_) = it.kind
                && wrapper_attr(&it.attrs, self.wrappers).is_some()
            {
                // the value is evaluated before the variable exists
                if let ItemKind::Var(v) = &mut it.kind
                    && let Some(e) = &mut v.init
                {
                    self.expr(e);
                }
                let Some(name) = (match &it.kind {
                    ItemKind::Var(v) => binding_name(&v.pattern),
                    _ => None,
                }) else {
                    declare(it, Where::Local, self.wrappers, self.diags);
                    continue;
                };
                self.hide(&name);
                self.hide(&format!("${name}"));
                if let Some(d) = declare(it, Where::Local, self.wrappers, self.diags) {
                    if let Some(chain) = &d.deferred {
                        deferred_init(rest, &d.name, &format!("_{}", d.name), chain);
                    }
                    if d.projected {
                        self.names.insert(format!("${}", d.name), d.reference(true));
                    }
                    self.names.insert(d.name.clone(), d.reference(false));
                }
                continue;
            }
            self.stmt(s);
        }
    }

    fn local_item(&mut self, it: &mut Item) {
        match &mut it.kind {
            ItemKind::Var(v) => {
                if let Some(e) = &mut v.init {
                    self.expr(e);
                }
                if let Some(b) = &mut v.getter {
                    self.block(b);
                }
                if let Some(a) = &mut v.setter {
                    self.accessor(a, "newValue");
                }
                let mut p = v.pattern.clone();
                self.pattern(&mut p, true);
            }
            ItemKind::Func(f) => {
                self.hide(&f.name.name.clone());
                self.item(it);
            }
            _ => self.item(it),
        }
    }

    fn stmt(&mut self, s: &mut Stmt) {
        match &mut s.kind {
            StmtKind::Item(it) => {
                if wrapper_attr(&it.attrs, self.wrappers).is_some() {
                    let mut stmts = [std::mem::replace(s, Stmt { kind: StmtKind::Break(None), span: Span::DUMMY })];
                    self.stmts(&mut stmts);
                    let [x] = stmts;
                    *s = x;
                } else {
                    self.local_item(it);
                }
            }
            StmtKind::Expr(e) | StmtKind::Throw(e) => self.expr(e),
            StmtKind::Return(e) => {
                if let Some(e) = e {
                    self.expr(e);
                }
            }
            StmtKind::Break(_) | StmtKind::Continue(_) | StmtKind::Fallthrough => {}
            StmtKind::Guard { conds, else_block } => {
                // the bindings are visible after the `guard`, not in its `else`
                let saved = self.names.clone();
                self.conds(conds);
                let after = std::mem::replace(&mut self.names, saved);
                self.block(else_block);
                self.names = after;
            }
            StmtKind::While { conds, body, .. } => {
                let saved = self.names.clone();
                self.conds(conds);
                self.block(body);
                self.names = saved;
            }
            StmtKind::Repeat { body, cond, .. } => {
                self.block(body);
                self.expr(cond);
            }
            StmtKind::For { pattern, seq, where_clause, body, .. } => {
                self.expr(seq);
                let saved = self.names.clone();
                self.pattern(pattern, true);
                if let Some(w) = where_clause {
                    self.expr(w);
                }
                self.block(body);
                self.names = saved;
            }
            StmtKind::Do { body, catches } => {
                self.block(body);
                for c in catches {
                    let saved = self.names.clone();
                    if c.patterns.is_empty() {
                        self.hide("error");
                    }
                    for p in &mut c.patterns {
                        self.pattern(p, false);
                    }
                    if let Some(w) = &mut c.where_clause {
                        self.expr(w);
                    }
                    self.block(&mut c.body);
                    self.names = saved;
                }
            }
            StmtKind::Defer(b) => self.block(b),
            StmtKind::Labeled(_, s) => self.stmt(s),
        }
    }

    /// Conditions, in order: each binding hides the wrapped variable of its name from what follows.
    fn conds(&mut self, cs: &mut [Condition]) {
        for c in cs {
            match c {
                Condition::Expr(e) => self.expr(e),
                Condition::OptionalBinding { pattern, init, .. } => {
                    match init {
                        Some(e) => self.expr(e),
                        // `if let x` of a wrapped `x`: `if let x = <x's value>`
                        None => {
                            if let Some(n) = binding_name(pattern)
                                && let Some(r) = self.names.get(&n)
                            {
                                *init = Some(r.expr(None, pattern.span, pattern.span));
                            }
                        }
                    }
                    self.pattern(pattern, true);
                }
                Condition::Case { pattern, init, .. } => {
                    self.expr(init);
                    self.pattern(pattern, false);
                }
            }
        }
    }

    /// A pattern's expressions; the names it binds (`binding`: a bare name binds) hide wrapped variables.
    fn pattern(&mut self, p: &mut Pattern, binding: bool) {
        match &mut p.kind {
            PatternKind::Wildcard | PatternKind::Is(_) => {}
            PatternKind::Ident(id) => {
                if binding {
                    self.hide(&id.name.clone());
                }
            }
            PatternKind::Binding { inner, .. } => self.pattern(inner, true),
            PatternKind::OptionalSome(inner) | PatternKind::Typed(inner, _) | PatternKind::Cast(inner, _) => self.pattern(inner, binding),
            PatternKind::Tuple(ps) => {
                for p in ps {
                    self.pattern(p, binding);
                }
            }
            PatternKind::EnumCase { payload, .. } => {
                for a in payload.iter_mut().flatten() {
                    self.pattern(&mut a.pattern, binding);
                }
            }
            PatternKind::Literal(e) => self.expr(e),
            PatternKind::Range { lo, hi, .. } => {
                for x in [lo, hi].into_iter().flatten() {
                    self.expr(x);
                }
            }
        }
    }

    /// `T.x` / `Self.x` / `Sub.x` of a wrapped static property.
    fn static_ref(&self, q: &Expr, n: &str) -> Option<Ref> {
        let owner = match &q.kind {
            ExprKind::Ident(t, g) if g.is_empty() && !self.names.contains_key(&t.name) => t.name.clone(),
            ExprKind::SelfType => self.self_ty.last().cloned().flatten()?,
            _ => return None,
        };
        let mut cur = Some(owner);
        while let Some(c) = cur {
            if let Some(r) = self.statics.get(&(c.clone(), n.to_string())) {
                return Some(r.clone());
            }
            cur = self.supers.get(&c).cloned();
        }
        None
    }

    fn args(&mut self, args: &mut [Arg]) {
        for a in args {
            self.expr(&mut a.value);
        }
    }

    fn expr(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Ident(id, g) if g.is_empty() => {
                if let Some(r) = self.names.get(&id.name) {
                    *e = r.expr(None, e.span, e.span);
                }
            }
            ExprKind::Member(q, n) => {
                if let Some(r) = self.static_ref(q, &n.name) {
                    let name_sp = n.span;
                    let q = std::mem::replace(&mut **q, Expr { kind: ExprKind::Nil, span: Span::DUMMY });
                    *e = r.expr(Some(q), e.span, name_sp);
                } else {
                    self.expr(q);
                }
            }
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Char(_)
            | ExprKind::Bool(_)
            | ExprKind::Nil
            | ExprKind::Ident(..)
            | ExprKind::SelfValue
            | ExprKind::Super
            | ExprKind::SelfType
            | ExprKind::Dollar(..)
            | ExprKind::Discard
            | ExprKind::ImplicitMember(_)
            | ExprKind::OperatorRef(_)
            | ExprKind::Macro(_)
            | ExprKind::Error => {}
            ExprKind::CasePattern(p) => self.pattern(p, false),
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Interp(x) = p {
                        self.expr(x);
                    }
                }
            }
            ExprKind::Specialize(b, _)
            | ExprKind::ForceUnwrap(b)
            | ExprKind::OptionalChain(b)
            | ExprKind::Unary(_, b)
            | ExprKind::InOut(b)
            | ExprKind::Try(_, b)
            | ExprKind::Await(b)
            | ExprKind::Ownership(_, b)
            | ExprKind::Paren(b)
            | ExprKind::Cast(b, _, _) => self.expr(b),
            ExprKind::Call(c, args) | ExprKind::Subscript(c, args) => {
                self.expr(c);
                self.args(args);
            }
            ExprKind::Binary(_, a, b) | ExprKind::Assign(_, a, b) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Ternary(a, b, c) => {
                self.expr(a);
                self.expr(b);
                self.expr(c);
            }
            ExprKind::Tuple(args) => self.args(args),
            ExprKind::Array(xs) => {
                for x in xs {
                    self.expr(x);
                }
            }
            ExprKind::Dictionary(kvs) => {
                for (k, v) in kvs {
                    self.expr(k);
                    self.expr(v);
                }
            }
            ExprKind::Closure(c) => {
                for cap in &c.captures {
                    if self.names.contains_key(&cap.name.name) {
                        self.diags.push(
                            Diagnostic::error(cap.name.span, format!("a capture list cannot capture the wrapped variable `{}`", cap.name.name))
                                .with_note(format!("capture its value with `let value = {}` before the closure, or use `{}` in the closure to share its storage", cap.name.name, cap.name.name)),
                        );
                    }
                }
                let saved = self.names.clone();
                for p in c.params.iter().flatten() {
                    if let Some(n) = &p.name {
                        self.hide(&n.name.clone());
                    }
                }
                self.stmts(&mut c.body.stmts);
                self.names = saved;
            }
            ExprKind::If(i) => self.if_expr(i),
            ExprKind::Switch(s) => {
                self.expr(&mut s.subject);
                for c in &mut s.cases {
                    let saved = self.names.clone();
                    for item in &mut c.items {
                        self.pattern(&mut item.pattern, false);
                        if let Some(w) = &mut item.where_clause {
                            self.expr(w);
                        }
                    }
                    self.stmts(&mut c.body);
                    self.names = saved;
                }
            }
            ExprKind::Range(a, b, _) => {
                for x in [a, b].into_iter().flatten() {
                    self.expr(x);
                }
            }
        }
    }

    fn if_expr(&mut self, i: &mut IfExpr) {
        let saved = self.names.clone();
        self.conds(&mut i.conds);
        self.block(&mut i.then_block);
        self.names = saved;
        match &mut i.else_branch {
            Some(ElseBranch::If(e)) => self.expr(e),
            Some(ElseBranch::Block(b)) => self.block(b),
            None => {}
        }
    }
}

/// A local declared without a value: the assignments `x = v` that come before any other use
/// of `x` (in order, also in the branches of an `if`) initialize its storage,
/// `_x = W(wrappedValue: v)`. Returns whether the variable may still be uninitialized.
fn deferred_init(stmts: &mut [Stmt], name: &str, storage: &str, chain: &Chain) -> bool {
    for s in stmts {
        if let StmtKind::Expr(e) = &mut s.kind {
            if let ExprKind::Assign(AssignOp::Assign, l, r) = &mut e.kind
                && matches!(&l.kind, ExprKind::Ident(i, g) if i.name == name && g.is_empty())
                && !mentions(&**r, name)
            {
                let sp = l.span;
                **l = Expr { kind: ExprKind::Ident(Ident { name: storage.to_string(), span: sp }, vec![]), span: sp };
                let v = std::mem::replace(&mut **r, Expr { kind: ExprKind::Nil, span: sp });
                **r = chain.make(Some(v));
                continue;
            }
            if let ExprKind::If(i) = &mut e.kind
                && !mentions(&i.conds, name)
            {
                deferred_if(i, name, storage, chain);
                return false;
            }
        }
        if mentions(s, name) {
            return false;
        }
    }
    true
}

fn deferred_if(i: &mut IfExpr, name: &str, storage: &str, chain: &Chain) {
    deferred_init(&mut i.then_block.stmts, name, storage, chain);
    match &mut i.else_branch {
        Some(ElseBranch::Block(b)) => {
            deferred_init(&mut b.stmts, name, storage, chain);
        }
        Some(ElseBranch::If(e)) => {
            if let ExprKind::If(i) = &mut e.kind
                && !mentions(&i.conds, name)
            {
                deferred_if(i, name, storage, chain);
            }
        }
        None => {}
    }
}
