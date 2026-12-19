//! Static dispatch of protocol-extension members that shadow a parent protocol's (#198).
//!
//! With `protocol Pet: Animal`, both `extension Animal` and `extension Pet` may declare
//! `func intro()` without it being a requirement. Swift picks one statically, by the static
//! type of the receiver: `Pet`'s for a `Dog: Pet`, a `T: Pet` or an `any Pet`; `Animal`'s for a
//! `T: Animal` or an `any Animal`, even when the value is a `Dog`.
//!
//! `Animal`'s member keeps its name in `trait Animal`; `Pet`'s is declared in `trait Pet` as
//! `ts_ext__Pet__intro` (see `item::ext_member_name`). A call picks the most refined protocol
//! that both declares a shadowing member and that the receiver's static type is known to
//! conform to, and calls that name; with none, the parent's member. When the receiver's type is
//! unknown, the call is reported as ambiguous rather than guessed.

use rustyswift_syntax::ast::*;

use super::Lcx;
use super::item::{ext_member_name, member_key};

/// Which member a call names.
pub enum ExtPick {
    /// the ordinary member (the root protocol's, or the type's own)
    Root,
    /// a refining protocol's shadowing member, by its Rust name
    Named(String),
    /// the receiver's static type cannot tell between several candidates
    Ambiguous,
}

impl Lcx<'_> {
    /// The member a call `recv.base(…)` with member key `key` names (`recv` `None`: implicit
    /// `self`).
    pub fn ext_dispatch(&self, recv: Option<&Expr>, key: &str, base: &str) -> ExtPick {
        let cands: Vec<&String> = self
            .shadow_exts
            .values()
            .flatten()
            .filter(|(p, m)| member_key(m).as_deref() == Some(key) && !self.ix.shadows_requirement(p, key))
            .map(|(p, _)| p)
            .collect();
        if cands.is_empty() {
            return ExtPick::Root;
        }
        let self_ty = || self.self_types.last().map(|n| crate::index::named_type(n));
        let ty = match recv.map(|e| &e.kind) {
            None | Some(ExprKind::SelfValue) => self_ty(),
            Some(_) => self.type_of(recv.unwrap()),
        };
        let Some(ty) = ty else {
            // a method of that name on a type that is not a protocol: not ours to decide
            let elsewhere = self
                .ix
                .methods_by_base
                .get(base)
                .is_some_and(|v| v.iter().any(|(o, _)| !self.ix.protocols.contains_key(o)));
            return if elsewhere { ExtPick::Root } else { ExtPick::Ambiguous };
        };
        let Some(known) = self.static_protocols(&ty, base) else { return ExtPick::Root };
        let applicable: Vec<&String> = cands.into_iter().filter(|p| known.contains(*p)).collect();
        if applicable.is_empty() {
            return ExtPick::Root;
        }
        // the most refined: it refines every other applicable one
        match applicable.iter().find(|p| {
            let owners = self.ix.owners_for(p);
            applicable.iter().all(|q| owners.contains(*q))
        }) {
            Some(p) => ExtPick::Named(ext_member_name(p, key)),
            None => ExtPick::Ambiguous,
        }
    }

    /// The protocols a value of static type `t` is known to conform to, transitively; `None`
    /// when the member `base` is the type's own (it wins over every extension) or `t` is not a
    /// type that conforms to protocols.
    pub(super) fn static_protocols(&self, t: &Type, base: &str) -> Option<Vec<String>> {
        let t = self.norm_cow(t);
        let heads: Vec<String> = match &t.kind {
            TypeKind::SelfType => self.self_types.last().cloned().into_iter().collect(),
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = &segs[0].name.name;
                if self.is_generic_name(n) {
                    self.generic_protocols(n)
                } else if !self.ix.protocols.contains_key(n)
                    && self.ix.type_members.get(n).is_some_and(|m| matches!(m.get(base), Some(crate::index::MemberKind::Method | crate::index::MemberKind::Computed)))
                {
                    return None;
                } else {
                    vec![n.clone()]
                }
            }
            TypeKind::Any(ps) | TypeKind::Some(ps) | TypeKind::Composition(ps) => {
                ps.iter().filter_map(crate::index::type_head_name).collect()
            }
            _ => return None,
        };
        let mut out: Vec<String> = vec![];
        for h in heads {
            for o in self.ix.owners_for(&h) {
                if !out.contains(&o) {
                    out.push(o);
                }
            }
        }
        Some(out)
    }
}
