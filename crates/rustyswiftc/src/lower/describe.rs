//! Swift-format printing of user types (issue #17): one `::rustyswift_rt::SwiftDescription` impl
//! per struct and enum. See `docs/DESIGN.md`, "Printing user types".

use crate::fx::{HashMap, HashSet};

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use rustyswift_syntax::ast::*;

use super::Lcx;
use super::ty::builtin_type;

/// What decides whether a crate type can print by reflection.
struct TypeShape {
    generics: Vec<String>,
    /// stored property / payload types (`None`: unannotated, a literal's builtin type)
    members: Vec<Option<Type>>,
    /// conforms to `CustomStringConvertible` / `CustomDebugStringConvertible`: always printable
    custom: bool,
    has_fn: bool,
}

fn is_fn_type(t: &Type) -> bool {
    matches!(t.kind, TypeKind::Function { .. })
}

fn head(t: &Type) -> Option<&str> {
    match &t.kind {
        TypeKind::Path(segs) if segs.len() == 1 => Some(&segs[0].name.name),
        _ => None,
    }
}

/// Rust std types the runtime gives a `SwiftDescription` (`rustyswift_rt::describe`, #427 gap 5):
/// `(module, name)`. A stored property of one of these types (`std.path.PathBuf`, or `PathBuf`
/// after `import std.path`) keeps its struct printable by reflection.
const STD_DESCRIBED: &[(&str, &str)] = &[
    ("path", "PathBuf"),
    ("ffi", "OsString"),
    ("ffi", "CString"),
    ("time", "Duration"),
    ("time", "Instant"),
    ("time", "SystemTime"),
    ("thread", "ThreadId"),
    ("cmp", "Ordering"),
    ("net", "IpAddr"),
    ("net", "Ipv4Addr"),
    ("net", "Ipv6Addr"),
    ("net", "SocketAddr"),
    ("net", "SocketAddrV4"),
    ("net", "SocketAddrV6"),
    ("collections", "HashMap"),
    ("collections", "HashSet"),
    ("collections", "BTreeMap"),
    ("collections", "BTreeSet"),
    ("collections", "VecDeque"),
    ("collections", "LinkedList"),
    ("io", "Error"),
    ("io", "ErrorKind"),
    ("num", "ParseIntError"),
    ("num", "ParseFloatError"),
    ("num", "TryFromIntError"),
    ("str", "ParseBoolError"),
    ("str", "Utf8Error"),
    ("string", "FromUtf8Error"),
    ("char", "ParseCharError"),
    ("char", "TryFromCharError"),
    ("fmt", "Error"),
    ("env", "VarError"),
    ("net", "AddrParseError"),
    ("time", "SystemTimeError"),
    ("sync.mpsc", "RecvError"),
    ("sync.mpsc", "TryRecvError"),
    ("ffi", "NulError"),
];

fn collect(items: &[Item], shapes: &mut HashMap<String, TypeShape>, custom: &mut HashSet<String>, std_names: &mut HashSet<String>) {
    for it in items {
        match &it.kind {
            ItemKind::Import(path) if path.len() >= 2 && path[0].name == "std" => {
                // `import std.time` brings `Duration`; `import std.time.Duration` brings it alone
                let segs: Vec<&str> = path[1..].iter().map(|i| i.name.as_str()).collect();
                let module = segs.join(".");
                let (parent, last) = (segs[..segs.len() - 1].join("."), segs[segs.len() - 1]);
                for (m, n) in STD_DESCRIBED {
                    if *m == module || (*m == parent && *n == last) {
                        std_names.insert(n.to_string());
                    }
                }
            }
            ItemKind::Struct(s) => {
                let mut members = vec![];
                for m in &s.members {
                    if let ItemKind::Var(v) = &m.kind
                        && v.getter.is_none()
                        && !m.mods.is_static
                    {
                        members.extend(crate::index::stored_names(&v.pattern, v.ty.as_ref()).into_iter().map(|(_, t)| t));
                    }
                }
                let has_fn = members.iter().flatten().any(is_fn_type);
                let c = s.inherits.iter().filter_map(head).any(|n| n == "CustomStringConvertible" || n == "CustomDebugStringConvertible");
                let generics = s.generics.params.iter().map(|p| p.name.name.clone()).collect();
                shapes.insert(s.name.name.clone(), TypeShape { generics, members, custom: c, has_fn });
                collect(&s.members, shapes, custom, std_names);
            }
            ItemKind::Enum(e) => {
                let members: Vec<Option<Type>> = e.cases.iter().flat_map(|c| c.payload.iter().flatten().map(|p| Some(p.ty.clone()))).collect();
                let has_fn = members.iter().flatten().any(is_fn_type);
                let c = e.inherits.iter().filter_map(head).any(|n| n == "CustomStringConvertible" || n == "CustomDebugStringConvertible");
                let generics = e.generics.params.iter().map(|p| p.name.name.clone()).collect();
                shapes.insert(e.name.name.clone(), TypeShape { generics, members, custom: c, has_fn });
                collect(&e.members, shapes, custom, std_names);
            }
            ItemKind::Extension(x) => {
                if x.inherits.iter().filter_map(head).any(|n| n == "CustomStringConvertible" || n == "CustomDebugStringConvertible")
                    && let Some(n) = head(&x.ty)
                {
                    custom.insert(n.to_string());
                }
                collect(&x.members, shapes, custom, std_names);
            }
            _ => {}
        }
    }
}

impl<'a> Lcx<'a> {
    /// The crate types that get a reflecting `SwiftDescription` impl: a greatest fixed point
    /// (assume every candidate is printable, then drop those with an unprintable member until
    /// nothing changes), so recursive and `indirect` types qualify.
    pub fn compute_printable(&mut self, file: &File) {
        let mut shapes = HashMap::default();
        let mut custom = HashSet::default();
        let mut std_names = HashSet::default();
        collect(&file.items, &mut shapes, &mut custom, &mut std_names);
        for n in &custom {
            if let Some(s) = shapes.get_mut(n) {
                s.custom = true;
            }
        }
        let mut set: HashSet<String> = shapes.iter().filter(|(_, s)| s.custom || !s.has_fn).map(|(n, _)| n.clone()).collect();
        loop {
            let drop: Vec<String> = set
                .iter()
                .filter(|n| {
                    let s = &shapes[*n];
                    !s.custom && !s.members.iter().flatten().all(|t| self.printable_type(t, &s.generics, &set, &std_names, 0))
                })
                .cloned()
                .collect();
            if drop.is_empty() {
                break;
            }
            for d in drop {
                set.remove(&d);
            }
        }
        self.printable = set;
    }

    /// Free generic functions whose type parameter `T` is printed: a parameter `x: T` (or `[T]`,
    /// `T?`) interpolated or passed to `print`, or passed on to a parameter of another such
    /// function whose type parameter is printed. A fixpoint over the call graph, so that
    /// `func twice<T>(_ x: T) { show(x) }` gets the same `SwiftDescription` bound as `show` (#216).
    pub fn compute_describe_params(&mut self, file: &File) {
        let funcs: Vec<&FuncDecl> = file
            .items
            .iter()
            .filter_map(|it| match &it.kind {
                ItemKind::Func(f) if !f.generics.params.is_empty() && f.body.is_some() => Some(f),
                _ => None,
            })
            .collect();
        // name → generic parameter each positional parameter's type is rooted in
        let root = |f: &FuncDecl, t: &Type| -> Option<String> {
            let mut t = t;
            while let TypeKind::Array(x) | TypeKind::Optional(x) = &t.kind {
                t = x;
            }
            match &t.kind {
                TypeKind::Path(segs) if segs.len() == 1 && f.generics.params.iter().any(|p| p.name.name == segs[0].name.name) => Some(segs[0].name.name.clone()),
                _ => None,
            }
        };
        let custom = |f: &FuncDecl, g: &str| {
            f.generics.params.iter().any(|p| p.name.name == g && p.bounds.iter().any(|b| matches!(&b.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "CustomStringConvertible")))
        };
        let mut need: HashMap<String, HashSet<String>> = HashMap::default();
        loop {
            let mut changed = false;
            for f in &funcs {
                let params: HashMap<String, String> =
                    f.params.iter().filter_map(|p| Some((p.name.as_ref()?.name.clone(), root(f, &p.ty)?))).collect();
                if params.is_empty() {
                    continue;
                }
                let mut found: Vec<String> = vec![];
                let param_of = |e: &Expr| match &e.kind {
                    ExprKind::Ident(n, ga) if ga.is_empty() => params.get(&n.name).cloned(),
                    _ => None,
                };
                super::class::walk_block(f.body.as_ref().unwrap(), &mut |e| {
                    match &e.kind {
                        ExprKind::Str(parts) => {
                            for p in parts {
                                if let StrPart::Interp(x) = p {
                                    found.extend(param_of(x));
                                }
                            }
                        }
                        ExprKind::Call(callee, args) => {
                            if let ExprKind::Ident(n, _) = &callee.kind {
                                if matches!(n.name.as_str(), "print" | "debugPrint") {
                                    found.extend(args.iter().filter(|a| a.label.is_none()).filter_map(|a| param_of(&a.value)));
                                } else if let Some(callee_needs) = need.get(&n.name)
                                    && let Some(g) = funcs.iter().find(|g| g.name.name == n.name && g.params.len() == args.len())
                                {
                                    for (gp, a) in g.params.iter().zip(args) {
                                        if root(g, &gp.ty).is_some_and(|r| callee_needs.contains(&r)) {
                                            found.extend(param_of(&a.value));
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                    true
                });
                for g in found {
                    if !custom(f, &g) && need.entry(f.name.name.clone()).or_default().insert(g) {
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        self.describe_params = need;
    }

    /// Does a value of this (non-generic) type print through `SwiftDescription`?
    pub(super) fn printable_value_type(&self, t: &Type) -> bool {
        self.printable_type(t, &[], &self.printable, &HashSet::default(), 0)
    }

    fn printable_type(&self, t: &Type, generics: &[String], set: &HashSet<String>, std_names: &HashSet<String>, depth: u32) -> bool {
        if depth > 16 {
            return false;
        }
        let go = |t: &Type| self.printable_type(t, generics, set, std_names, depth + 1);
        match &t.kind {
            TypeKind::Array(e) | TypeKind::Optional(e) => go(e),
            TypeKind::Dictionary(k, v) => go(k) && go(v),
            TypeKind::Tuple(ts, _) => ts.len() <= 6 && ts.iter().all(go),
            TypeKind::SelfType => true,
            // `std.path.PathBuf`, `std.collections.BTreeMap<Int, String>`
            TypeKind::Path(segs) if segs.len() >= 3 && segs[0].name.name == "std" => {
                let (last, module) = (&segs[segs.len() - 1], &segs[1..segs.len() - 1]);
                let module = module.iter().map(|s| s.name.name.as_str()).collect::<Vec<_>>().join(".");
                segs[..segs.len() - 1].iter().all(|s| s.generic_args.is_empty())
                    && STD_DESCRIBED.iter().any(|(m, n)| *m == module && *n == last.name.name)
                    && last.generic_args.iter().all(go)
            }
            TypeKind::Path(segs) if segs.len() == 1 => {
                let (n, ga) = (&segs[0].name.name, &segs[0].generic_args);
                if generics.contains(n) {
                    return true;
                }
                if let Some(target) = self.ix.alias_targets.get(n) {
                    return go(target);
                }
                if set.contains(n) {
                    return ga.iter().all(go);
                }
                // a class reference prints as `main.C` (or its `description`)
                if self.is_class(n) {
                    return ga.iter().all(go);
                }
                if self.ix.types.contains(n) {
                    return false;
                }
                // an imported std type, unless the name is a Swift core one (`Error`)
                if std_names.contains(n) && n != "Error" && builtin_type(n).is_none() {
                    return ga.iter().all(go);
                }
                match n.as_str() {
                    "Array" | "ArraySlice" | "Optional" | "Dictionary" | "Set" | crate::lazy_props::STORAGE => ga.iter().all(go),
                    "Void" => true,
                    _ => builtin_type(n).is_some() && ga.is_empty() && !matches!(n.as_str(), "Result"),
                }
            }
            _ => false,
        }
    }

    /// The `SwiftDescription` impl of a struct or enum, if it gets one.
    #[allow(clippy::too_many_arguments)]
    pub fn description_impl(
        &mut self,
        name: &Ident,
        decl_generics: &Generics,
        g: &r::Generics,
        self_ty: &Box<r::Ty>,
        conformances: &[&Type],
        body: DescribeBody<'_>,
        sp: rustc_span::Span,
    ) -> Option<Box<r::Item>> {
        let names: Vec<&str> = conformances.iter().filter_map(|t| head(t)).collect();
        // directly, or through a protocol refining it (`struct A: Named`, `protocol Named:
        // CustomStringConvertible`)
        let inherited = |p: &str| names.iter().any(|n| self.ix.protocols.contains_key(*n) && self.ix.owners_for(n).iter().any(|o| o == p));
        let csc = names.contains(&"CustomStringConvertible") || inherited("CustomStringConvertible");
        let cdsc = names.contains(&"CustomDebugStringConvertible") || inherited("CustomDebugStringConvertible");
        if !csc && !cdsc && !self.printable.contains(&name.name) {
            return None;
        }
        fn rt(s: &str) -> [&str; 2] {
            ["rustyswift_rt", s]
        }
        let mut items = ThinVec::new();
        // fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) { n.name("Point"); n.arg::<T>(); }
        {
            let mut st = ThinVec::new();
            // a file-private type renamed per file prints its own name (#240)
            // a nested type prints `Token`, or `main.Parser.Token` when qualified (#280)
            let plain = crate::file_private::source_name(&name.name);
            let (lit, m) = if plain.contains("__nested__") || crate::local_types::is_local(plain) { (crate::nested::qualified_name(plain), "nested") } else { (plain.to_string(), "name") };
            let lit = self.rb.str_lit(&lit, sp);
            // a library's type is qualified by its module: `Kit.Priority.high`
            let (m, args) = if self.library && self.with_core {
                ("in_module", thin_vec![self.rb.str_lit(&self.module_name(), sp), lit])
            } else {
                (m, thin_vec![lit])
            };
            st.push(self.rb.semi(self.rb.method(self.rb.expr_ident("__n", sp), m, sp, args, sp)));
            if !(csc || cdsc) {
                for p in &decl_generics.params {
                    let t = self.rb.ty_name(&p.name.name, sp);
                    let c = self.method_turbofish(self.rb.expr_ident("__n", sp), "arg", t, ThinVec::new(), sp);
                    st.push(self.rb.semi(c));
                }
            }
            let tn = self.rb.ty_path(self.rb.global_path(&rt("TypeName"), sp));
            let pty = self.rb.ty_ref(true, tn, sp);
            let f = self.rb.fn_(
                self.rb.ident("ts_type_name", sp),
                self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
                thin_vec![self.rb.param(self.rb.pat_ident("__n", false, sp), pty, sp)],
                None,
                Some(self.rb.block(st, sp)),
                false,
                sp,
            );
            items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, sp));
        }
        let string_ty = || ["std", "string", "String"];
        let mut forward = |this: &mut Self, fname: &str, body: Box<r::Expr>| {
            let ret = this.rb.ty_path(this.rb.global_path(&string_ty(), sp));
            let f = this.rb.fn_(
                this.rb.ident(fname, sp),
                this.rb.generics(ThinVec::new(), ThinVec::new(), sp),
                thin_vec![this.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), sp)],
                Some(ret),
                Some(this.rb.block_of_expr(body)),
                false,
                sp,
            );
            items.push(this.rb.assoc(r::AssocItemKind::Fn(f), false, sp));
        };
        if csc || cdsc {
            let self_dd = |this: &mut Self| this.rb.call(this.rb.expr_path(this.rb.path(&["Self", "debugDescription"], sp)), thin_vec![this.rb.expr_ident("self", sp)], sp);
            if csc {
                let b = self.rb.call_global(&["std", "string", "ToString", "to_string"], thin_vec![self.rb.expr_ident("self", sp)], sp);
                forward(self, "description", b);
            } else {
                let b = self_dd(self);
                forward(self, "description", b);
            }
            if cdsc {
                let b = self_dd(self);
                forward(self, "debugDescription", b);
            }
            let path = self.rb.global_path(&rt("SwiftDescription"), sp);
            return Some(self.rb.impl_(g.clone(), Some(path), self_ty.clone(), items, sp));
        }
        // fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) { … }
        let m = |this: &Self| this.rb.expr_ident("__m", sp);
        let field = |this: &mut Self, label: &str, v: Box<r::Expr>| {
            let l = this.rb.str_lit(label, sp);
            this.rb.semi(this.rb.method(m(this), "field", sp, thin_vec![l, v], sp))
        };
        let self_t = self.rb.ty_name("Self", sp);
        let mut st = ThinVec::new();
        match body {
            DescribeBody::Struct(fields) => {
                let c = self.method_turbofish(m(self), "ts_struct", self_t, ThinVec::new(), sp);
                st.push(self.rb.semi(c));
                for f in fields {
                    let fe = self.rb.field(self.rb.expr_ident("self", sp), &f, sp, sp);
                    let r = self.rb.addr_of(false, fe, sp);
                    // a `lazy var`'s storage prints under Swift's name for it
                    let label = match f.strip_prefix(crate::lazy_props::STORAGE_PREFIX) {
                        Some(n) => format!("$__lazy_storage_$_{n}"),
                        None => f.to_string(),
                    };
                    st.push(field(self, &label, r));
                }
            }
            DescribeBody::Enum(cases) => {
                let c = self.method_turbofish(m(self), "ts_enum", self_t, ThinVec::new(), sp);
                st.push(self.rb.semi(c));
                let mut arms = ThinVec::new();
                for c in cases {
                    let path = self.rb.path(&["Self", &c.name.name], sp);
                    let cl = self.rb.str_lit(&c.name.name, sp);
                    let mut body = thin_vec![self.rb.semi(self.rb.method(m(self), "case", sp, thin_vec![cl], sp))];
                    let pat = match &c.payload {
                        None => self.rb.pat_path(path),
                        Some(ps) => {
                            let all_labeled = !ps.is_empty() && ps.iter().all(|p| p.label.is_some());
                            let binds: Vec<String> = (0..ps.len()).map(|i| format!("__{i}")).collect();
                            let info = self.ix.case_in(&name.name, &c.name.name).map(|(_, i)| i.clone());
                            for (i, (p, b)) in ps.iter().zip(&binds).enumerate() {
                                let label = p.label.as_ref().map_or("", |l| l.name.as_str());
                                let mut v = self.rb.expr_ident(b, sp);
                                // an `indirect` payload (`Rc<T>`): the value inside
                                if info.as_ref().is_some_and(|i2| i2.is_boxed(i)) {
                                    v = self.rb.addr_of(false, self.rb.deref(self.rb.deref(v, sp), sp), sp);
                                }
                                body.push(field(self, label, v));
                            }
                            if all_labeled {
                                let fs = ps.iter().zip(&binds).map(|(p, b)| (self.ident(p.label.as_ref().expect("labeled")), self.rb.pat_ident(b, false, sp))).collect();
                                self.rb.pat_struct(path, fs, sp)
                            } else {
                                let pats = binds.iter().map(|b| *self.rb.pat_ident(b, false, sp)).collect();
                                self.rb.pat_tuple_struct(path, pats, sp)
                            }
                        }
                    };
                    let b = self.rb.block_expr(self.rb.block(body, sp), None);
                    arms.push(self.rb.arm(pat, None, b, sp));
                }
                if !arms.is_empty() {
                    st.push(self.rb.semi(self.rb.match_(self.rb.expr_ident("self", sp), arms, sp)));
                }
            }
        }
        let mirror = self.rb.ty_path(self.rb.global_path(&rt("Mirror"), sp));
        let mty = self.rb.ty_ref(true, mirror, sp);
        let f = self.rb.fn_(
            self.rb.ident("ts_reflect", sp),
            self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
            thin_vec![
                self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), sp),
                self.rb.param(self.rb.pat_ident("__m", false, sp), mty, sp)
            ],
            None,
            Some(self.rb.block(st, sp)),
            false,
            sp,
        );
        items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, sp));
        // every type parameter must be printable too
        let mut g = g.clone();
        for p in g.params.iter_mut() {
            let path = self.rb.global_path(&rt("SwiftDescription"), sp);
            p.bounds.push(self.rb.trait_bound(path, false));
        }
        let path = self.rb.global_path(&rt("SwiftDescription"), sp);
        Some(self.rb.impl_(g, Some(path), self_ty.clone(), items, sp))
    }
}

/// What `ts_reflect` lists.
pub enum DescribeBody<'x> {
    /// stored property names, in declaration order
    Struct(Vec<String>),
    Enum(&'x [EnumCase]),
}

/// The inherent methods of a generic type that print a value of one of the type's parameters
/// `own` (#233), with the parameters they print: syntactically, a stored property (`v`,
/// `self.v`) or a method parameter whose declared type is rooted in a parameter (`T`, `[T]`,
/// `T?`) that is interpolated or passed to `print`; then, to a fixpoint, the methods that call
/// such a method (`show()`, `self.show()`), so the caller gets the same bound.
pub fn describe_methods(own: &HashSet<String>, members: &[&Item]) -> HashMap<String, HashSet<String>> {
    let root = |t: &Type| -> Option<String> {
        let mut t = t;
        while let TypeKind::Array(x) | TypeKind::Optional(x) = &t.kind {
            t = x;
        }
        head(t).filter(|n| own.contains(*n)).map(str::to_string)
    };
    let fields: HashMap<String, String> = members
        .iter()
        .filter_map(|m| match &m.kind {
            ItemKind::Var(v) if v.getter.is_none() && !m.mods.is_static => {
                let PatternKind::Ident(n) = &v.pattern.kind else { return None };
                Some((n.name.clone(), root(v.ty.as_ref()?)?))
            }
            _ => None,
        })
        .collect();
    let funcs: Vec<&FuncDecl> = members
        .iter()
        .filter_map(|m| match &m.kind {
            ItemKind::Func(f) if f.body.is_some() && !m.mods.is_static => Some(f),
            _ => None,
        })
        .collect();
    let mut need: HashMap<String, HashSet<String>> = HashMap::default();
    loop {
        let mut changed = false;
        for f in &funcs {
            let mut vars = fields.clone();
            for p in &f.params {
                if let Some(n) = &p.name {
                    match root(&p.ty) {
                        Some(r) => vars.insert(n.name.clone(), r),
                        None => vars.remove(&n.name),
                    };
                }
            }
            let rooted = |e: &Expr| match &e.kind {
                ExprKind::Ident(n, ga) if ga.is_empty() => vars.get(&n.name).cloned(),
                ExprKind::Member(b, n) if matches!(b.kind, ExprKind::SelfValue) => fields.get(&n.name).cloned(),
                _ => None,
            };
            let mut found: Vec<String> = vec![];
            super::class::walk_block(f.body.as_ref().unwrap(), &mut |e| {
                match &e.kind {
                    ExprKind::Str(parts) => {
                        for p in parts {
                            if let StrPart::Interp(x) = p {
                                found.extend(rooted(x));
                            }
                        }
                    }
                    ExprKind::Call(callee, args) => {
                        let called = match &callee.kind {
                            ExprKind::Ident(n, _) => Some(&n.name),
                            ExprKind::Member(b, n) if matches!(b.kind, ExprKind::SelfValue) => Some(&n.name),
                            _ => None,
                        };
                        match called {
                            Some(n) if matches!(n.as_str(), "print" | "debugPrint") => {
                                found.extend(args.iter().filter(|a| a.label.is_none()).filter_map(|a| rooted(&a.value)));
                            }
                            Some(n) => found.extend(need.get(n).into_iter().flatten().cloned()),
                            None => {}
                        }
                    }
                    _ => {}
                }
                true
            });
            for g in found {
                if need.entry(f.name.name.clone()).or_default().insert(g) {
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    need
}
