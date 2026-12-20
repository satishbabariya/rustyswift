//! Swift's `private` members (SE-0169): a `private` member of a type is visible in the type's
//! declaration and in the extensions of the type in the same file, and nowhere else. A use
//! elsewhere is Swift's error ("'x' is inaccessible due to 'private' protection level").
//!
//! This is a check of the frontend only: the Rust visibility of the member stays what it was (a
//! member that is not `pub(crate)`, so another file of the module cannot reach it, `module.rs`).
//! A file is one Rust module, so within the file only this check tells `private` from
//! `fileprivate`.
//!
//! The declaration and each extension of a type are its *regions* (their spans; a type nested in
//! another is inside the enclosing type's region, so it sees the enclosing type's private members,
//! as in Swift). A use is checked where the lowering meets it ([`Lcx::check_private`]): `x.m`,
//! `x.m(…)`, `T.m`, a bare `m` meaning `self.m`, `x[i]` (a private subscript) and `T(…)` (a private
//! initializer). The member is looked up on the receiver's type, then its superclasses and the
//! protocols whose extensions it gets members from; of an overloaded name, only the declarations
//! with the call's argument labels count.

use crate::fx::{HashMap, HashSet};

use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::Lcx;
use super::expr::TypeRef;

/// One declaration of a member name in a type.
#[derive(Clone, Debug)]
struct MemberDecl {
    /// a function's or an initializer's argument labels; `None` for a property or a subscript
    labels: Option<Vec<Option<String>>>,
    private: bool,
    /// `fileprivate`: visible in the file that declares it
    fileprivate: bool,
    /// the member's own declaration
    span: Span,
}

#[derive(Default)]
pub struct Access {
    /// each type's declaration and extensions
    regions: HashMap<String, Vec<Span>>,
    /// each type's members, by name (`init` and `subscript` included)
    members: HashMap<String, HashMap<String, Vec<MemberDecl>>>,
    /// the names of the private members (most uses need no further look)
    private_names: HashSet<String>,
    /// the structs whose memberwise initializer is private: no initializer in the declaration,
    /// and a private stored property (each with its declaration's span, and whether the
    /// properties are only `fileprivate`, so the initializer is visible in the file)
    private_memberwise: HashMap<String, (Span, bool)>,
    /// the byte range of each file of the module
    pub files: Vec<(u32, u32)>,
    /// uses already checked (the lowering may meet an expression more than once)
    seen: HashSet<(u32, u32)>,
    /// callees checked with their call's argument labels
    callees: HashSet<(u32, u32)>,
}

impl Access {
    /// The types and members of the module's own items (`overloads`: the Rust names of functions
    /// overloaded by parameter type, which are recorded under their Swift name).
    pub fn collect(&mut self, items: &[Item], overloads: &crate::overloads::Overloads) {
        let renamed: HashMap<&str, &str> = overloads.iter().flat_map(|(k, cs)| cs.iter().map(move |c| (c.name.as_str(), k.2.as_str()))).collect();
        for it in items {
            let (ty, members): (&str, &[Item]) = match &it.kind {
                ItemKind::Struct(s) | ItemKind::Class(s) => (&s.name.name, &s.members),
                ItemKind::Enum(e) => (&e.name.name, &e.members),
                ItemKind::Protocol(p) => (&p.name.name, &p.members),
                ItemKind::Extension(x) => match &x.ty.kind {
                    TypeKind::Path(segs) if let Some(last) = segs.last() => (&last.name.name, &x.members),
                    _ => continue,
                },
                _ => continue,
            };
            if it.span.lo == it.span.hi {
                continue;
            }
            self.regions.entry(ty.to_string()).or_default().push(it.span);
            if let ItemKind::Struct(sd) = &it.kind {
                let stored = |m: &Item| match &m.kind {
                    ItemKind::Var(v) if !m.mods.is_static && v.getter.is_none() => crate::index::stored_names(&v.pattern, v.ty.as_ref()).into_iter().map(|(n, _)| n).collect(),
                    _ => vec![],
                };
                let names: Vec<String> = sd.members.iter().flat_map(stored).collect();
                // (a property wrapper's storage `_x` is private, its `x` is not, `wrappers.rs`)
                let hidden = |vis: Visibility| sd.members.iter().filter(|m| m.vis == vis).flat_map(stored).any(|n| !n.strip_prefix('_').is_some_and(|w| names.iter().any(|x| x == w)));
                let (private, fileprivate) = (hidden(Visibility::Private), hidden(Visibility::FilePrivate));
                if (private || fileprivate) && !sd.members.iter().any(|m| matches!(m.kind, ItemKind::Init(_))) {
                    self.private_names.insert("init".to_string());
                    self.private_memberwise.insert(ty.to_string(), (it.span, !private));
                }
            }
            let table = self.members.entry(ty.to_string()).or_default();
            for m in members {
                let private = m.vis == Visibility::Private;
                let fileprivate = m.vis == Visibility::FilePrivate;
                let labels = |ps: &[Param]| Some(ps.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect::<Vec<_>>());
                let decls: Vec<(String, Option<Vec<Option<String>>>)> = match &m.kind {
                    ItemKind::Func(f) => {
                        let n = renamed.get(f.name.name.as_str()).copied().unwrap_or(&f.name.name);
                        vec![(n.to_string(), labels(&f.params))]
                    }
                    ItemKind::Init(i) => vec![("init".to_string(), labels(&i.params))],
                    ItemKind::Var(v) => crate::index::stored_names(&v.pattern, v.ty.as_ref()).into_iter().map(|(n, _)| (n, None)).collect(),
                    ItemKind::Subscript(_) => vec![("subscript".to_string(), None)],
                    _ => vec![],
                };
                for (n, labels) in decls {
                    if private || fileprivate {
                        self.private_names.insert(n.clone());
                    }
                    table.entry(n).or_default().push(MemberDecl { labels, private, fileprivate, span: m.span });
                }
            }
        }
    }

    fn file_of(&self, sp: Span) -> Option<usize> {
        self.files.iter().position(|(lo, hi)| *lo <= sp.lo && sp.lo <= *hi)
    }

    /// Is `d` visible at `at`: inside a region, in the same file, of the type whose region
    /// declares it (the innermost one; a member a pass copied into another type keeps the span
    /// of its declaration)?
    fn visible(&self, d: &MemberDecl, at: Span) -> bool {
        if d.fileprivate {
            return self.file_of(d.span) == self.file_of(at);
        }
        if !d.private {
            return true;
        }
        let inside = |r: &Span, s: Span| r.lo <= s.lo && s.hi <= r.hi;
        let Some((owner, region)) = self
            .regions
            .iter()
            .flat_map(|(t, rs)| rs.iter().map(move |r| (t, *r)))
            .filter(|(_, r)| inside(r, d.span))
            .min_by_key(|(_, r)| r.hi - r.lo)
        else {
            return true;
        };
        let file = self.file_of(region);
        self.regions[owner].iter().any(|r| self.file_of(*r) == file && inside(r, at))
    }
}

impl Lcx<'_> {
    /// Swift's error for a use of a `private` member outside the declaration of its type and
    /// the type's extensions in the same file (see the module's documentation).
    pub(super) fn check_private(&mut self, e: &Expr) {
        if self.access.private_names.is_empty() || e.span.lo == e.span.hi {
            return;
        }
        let labels = |args: &[Arg]| args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect::<Vec<_>>();
        match &e.kind {
            ExprKind::Call(callee, args) => match &callee.kind {
                ExprKind::Member(b, n) if self.access.private_names.contains(&n.name) => {
                    self.access.callees.insert((callee.span.lo, callee.span.hi));
                    if let Some(owner) = self.access_owner(b) {
                        self.check_member(&owner, &n.name, Some(labels(args)), n.span, false);
                    }
                }
                ExprKind::Ident(id, _) if self.access.private_names.contains(&id.name) && (self.implicit_member_of(id).is_some() || self.inherited_member(&id.name)) => {
                    self.access.callees.insert((callee.span.lo, callee.span.hi));
                    if let Some(owner) = self.self_types.last().cloned() {
                        self.check_member(&owner, &id.name, Some(labels(args)), id.span, false);
                    }
                }
                ExprKind::Ident(..) if self.access.private_names.contains("init") => {
                    if let Some(TypeRef::Named(t, _)) = self.type_ref_of(callee)
                        && self.ix.types.contains(&t)
                    {
                        self.check_member(&t, "init", Some(labels(args)), callee.span, true);
                    }
                }
                _ => {}
            },
            ExprKind::Member(b, n) => {
                if self.access.callees.contains(&(e.span.lo, e.span.hi)) || !self.access.private_names.contains(&n.name) {
                    return;
                }
                if let Some(owner) = self.access_owner(b) {
                    self.check_member(&owner, &n.name, None, n.span, false);
                }
            }
            ExprKind::Ident(id, _) if self.access.private_names.contains(&id.name) && !self.access.callees.contains(&(e.span.lo, e.span.hi)) => {
                if (self.implicit_member_of(id).is_some() || self.inherited_member(&id.name))
                    && let Some(owner) = self.self_types.last().cloned()
                {
                    self.check_member(&owner, &id.name, None, id.span, false);
                }
            }
            ExprKind::Subscript(b, _) if self.access.private_names.contains("subscript") => {
                if let Some(owner) = self.access_owner(b) {
                    self.check_member(&owner, "subscript", None, e.span, false);
                }
            }
            _ => {}
        }
    }

    /// A bare name in a class's method that names a member of a superclass (`h()` for an
    /// inherited `h`), not a local or a free function.
    fn inherited_member(&self, name: &str) -> bool {
        let Some(t) = self.self_types.last() else { return false };
        !self.fns.last().is_some_and(|f| f.locals.contains(name))
            && !self.ix.funcs_by_base.contains_key(name)
            && self.ix.hierarchy.ancestors(t).iter().any(|a| self.access.members.get(a).is_some_and(|m| m.contains_key(name)))
    }

    /// The program's type whose member `b.m` names: `b`'s type, or the type `b` names (`T.m`).
    fn access_owner(&self, b: &Expr) -> Option<String> {
        match self.type_ref_of(b) {
            Some(TypeRef::Named(t, _)) => return self.ix.types.contains(&t).then_some(t),
            Some(TypeRef::SelfType) => return self.self_types.last().cloned(),
            Some(TypeRef::Builtin(..)) => return None,
            None => {}
        }
        let t = self.type_of(b)?;
        let mut t = self.norm_ty(&t);
        while let TypeKind::Optional(inner) = t.kind {
            t = *inner;
        }
        match &t.kind {
            TypeKind::Path(segs) if segs.len() == 1 && self.ix.types.contains(&segs[0].name.name) => Some(segs[0].name.name.clone()),
            TypeKind::SelfType => self.self_types.last().cloned(),
            _ => None,
        }
    }

    fn check_member(&mut self, owner: &str, name: &str, labels: Option<Vec<Option<String>>>, at: Span, init: bool) {
        if !self.access.private_names.contains(name) || at.lo == at.hi || !self.access.seen.insert((at.lo, at.hi)) {
            return;
        }
        // a struct's memberwise initializer, private as its private stored properties are
        // (the one without arguments, when every property has a default, is not)
        if init
            && labels.as_ref().is_some_and(|l| !l.is_empty())
            && let Some(&(decl, file_only)) = self.access.private_memberwise.get(owner)
            && !self.access.members.get(owner).and_then(|m| m.get("init")).is_some_and(|ds| ds.iter().any(|d| d.labels == labels))
            && !self.access.visible(&MemberDecl { labels: None, private: !file_only, fileprivate: file_only, span: decl }, at)
        {
            let level = if file_only { "fileprivate" } else { "private" };
            let msg = format!("'{}' initializer is inaccessible due to '{level}' protection level", crate::nested::qualified_name(owner));
            let note = format!("the memberwise initializer of `{}` is `{level}`, as a stored property is; declare an `init` for other code to call", crate::nested::qualified_name(owner));
            self.diags.push(rustyswift_syntax::Diagnostic::error(at, msg).with_note(note));
            return;
        }
        // the type that declares it: the receiver's type, a superclass, or a protocol whose
        // extension gives the type its members
        let mut owners = vec![owner.to_string()];
        owners.extend(self.ix.hierarchy.ancestors(owner));
        owners.extend(self.ix.owners_for(owner));
        let Some((decl_owner, decls)) = owners.iter().find_map(|o| self.access.members.get(o).and_then(|m| m.get(name)).map(|d| (o.clone(), d.clone()))) else {
            return;
        };
        // of an overloaded name, the declarations with the call's labels (else those of any
        // function, since defaulted parameters may be left out)
        let decls: Vec<MemberDecl> = match &labels {
            Some(ls) => {
                let exact: Vec<MemberDecl> = decls.iter().filter(|d| d.labels.as_ref() == Some(ls)).cloned().collect();
                if !exact.is_empty() {
                    exact
                } else if decls.iter().any(|d| d.labels.is_some()) {
                    decls.into_iter().filter(|d| d.labels.is_some()).collect()
                } else {
                    decls
                }
            }
            None => decls,
        };
        if decls.is_empty() || !decls.iter().all(|d| (d.private || d.fileprivate) && !self.access.visible(d, at)) {
            return;
        }
        let file_only = decls.iter().all(|d| d.fileprivate);
        let level = if file_only { "fileprivate" } else { "private" };
        let msg = if init {
            format!("'{}' initializer is inaccessible due to '{level}' protection level", crate::nested::qualified_name(&decl_owner))
        } else {
            format!("'{name}' is inaccessible due to '{level}' protection level")
        };
        let note = if file_only {
            format!("a `fileprivate` member of `{}` is visible only in the file that declares it", crate::nested::qualified_name(&decl_owner))
        } else {
            format!(
                "a `private` member is visible only in the declaration of `{}` and its extensions in the same file; use `fileprivate` for the whole file",
                crate::nested::qualified_name(&decl_owner)
            )
        };
        let d = rustyswift_syntax::Diagnostic::error(at, msg).with_note(note);
        self.diags.push(d);
    }
}
