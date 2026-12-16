//! Types of stored properties (and stored statics, #194) declared without an annotation (#124).
//!
//! A Rust field needs a type, so `var best = Int.min` or `var stats = Stats()` inside a struct
//! or class must get one before the type is lowered. The index only knows literal and
//! constructor initializers; this pass asks the type environment (`type_of`) about every other
//! one, in the context of the type that declares the property (its generic parameters and
//! `Self`), and writes the answer into the AST as if it had been annotated. The index is then
//! rebuilt from the annotated file, so field types are known everywhere (member access,
//! memberwise initializers, `self.x` in methods).
//!
//! An initializer whose type the environment cannot tell keeps the old error, which now says
//! that inference failed and asks for an annotation.

use tswift_syntax::ast::*;

use super::{FnCtx, Lcx};

impl Lcx<'_> {
    /// Annotates the stored properties of every struct and class in `file` whose type can be
    /// inferred from the initializer. Returns `true` when anything changed.
    pub fn infer_stored_types(&mut self, file: &mut File) -> bool {
        let mut changed = false;
        for item in &mut file.items {
            changed |= self.infer_in_item(item);
        }
        changed
    }

    fn infer_in_item(&mut self, item: &mut Item) -> bool {
        let (name, generics, members, stored_ok) = match &mut item.kind {
            ItemKind::Struct(s) | ItemKind::Class(s) => (s.name.name.clone(), s.generics.clone(), &mut s.members, true),
            ItemKind::Enum(e) => (e.name.name.clone(), e.generics.clone(), &mut e.members, false),
            ItemKind::Extension(x) => match &x.ty.kind {
                TypeKind::Path(segs) if segs.len() == 1 => (segs[0].name.name.clone(), Generics::default(), &mut x.members, false),
                _ => return false,
            },
            _ => return false,
        };
        self.self_types.push(name);
        self.generic_names.push(generics.params.iter().map(|p| p.name.name.clone()).collect());
        self.fns.push(FnCtx { is_static: true, ..FnCtx::default() });
        let mut changed = false;
        for m in members.iter_mut() {
            // nested types
            changed |= self.infer_in_item(m);
            // stored statics too, on any type: `static let fav = Color(rawValue: 2)` is a
            // `Color?` wherever it is read (#194)
            if !stored_ok && !m.mods.is_static {
                continue;
            }
            let ItemKind::Var(v) = &mut m.kind else { continue };
            if v.ty.is_some() || v.getter.is_some() || !matches!(v.pattern.kind, PatternKind::Ident(_)) {
                continue;
            }
            let Some(init) = &v.init else { continue };
            if crate::index::swift_literal_type(init).is_some() {
                continue;
            }
            if let Some(t) = self.type_of(init).filter(|t| !has_infer(t)) {
                v.ty = Some(Type { kind: t.kind, span: v.pattern.span });
                changed = true;
            }
        }
        self.fns.pop();
        self.generic_names.pop();
        self.self_types.pop();
        changed
    }
}

/// A type with a part the environment did not know (`[_]`, `_?`): not usable as a field type.
fn has_infer(t: &Type) -> bool {
    match &t.kind {
        TypeKind::Infer => true,
        TypeKind::Path(segs) => segs.iter().any(|s| s.generic_args.iter().any(has_infer)),
        TypeKind::Array(e) | TypeKind::Optional(e) => has_infer(e),
        TypeKind::Dictionary(k, v) => has_infer(k) || has_infer(v),
        TypeKind::Tuple(ts, _) => ts.iter().any(has_infer),
        TypeKind::Function { params, ret, .. } => params.iter().any(has_infer) || has_infer(ret),
        _ => false,
    }
}
