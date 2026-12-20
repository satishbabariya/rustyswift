//! Stored-property defaults that construct their own struct again (#362).
//!
//! A default (`var kids: [V] = flag ? [V()] : []`) is normally inlined at each memberwise
//! construction that leaves the field out. A default that inlines itself again (here, `V()`
//! leaves `kids` out) would expand forever. So such a default is lowered once, as an associated
//! function `__default_<field>()` of the struct, and each construction calls it. That is Swift's
//! semantics: the default is evaluated per construction, and it recurses at run time only if the
//! program really does. Every other default is still inlined.

use crate::fx::{HashMap, HashSet};
use std::rc::Rc;

use rustyswift_syntax::ast::*;

use super::Lcx;
use super::class::walk_expr;

/// A default that another default may inline: `(struct, field)`.
type Key = (String, String);

/// What a construction in a default inlines.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Use {
    Default(Key),
    /// a construction whose type is not known here (`.init(…)`): assume the worst
    Unknown,
}

/// A construction's target.
enum Target {
    Struct(String),
    Unknown,
}

impl<'a> Lcx<'a> {
    /// The name of the associated function that computes the default of `field`.
    pub fn default_fn_name(field: &str) -> String {
        format!("__default_{field}")
    }

    /// Does the default function of a field of type `t` return it in a one-element array? A
    /// function type as a return type is `impl FnMut`, but a stored closure is an `Rc<dyn Fn>`;
    /// an array element has the stored form.
    pub fn default_fn_wrapped(&self, t: &Type) -> bool {
        match &self.norm_cow(t).kind {
            TypeKind::Function { .. } => true,
            TypeKind::Optional(i) => matches!(self.norm_cow(i).kind, TypeKind::Function { .. }),
            _ => false,
        }
    }

    /// Is the default of `owner.field` lowered to a function rather than inlined?
    pub fn default_out_of_line(&mut self, owner: &str, field: &str) -> bool {
        self.out_of_line_defaults().contains(&(owner.to_string(), field.to_string()))
    }

    /// Does a stored-property default of the struct `name` name its generic parameters?
    pub fn defaults_name_generics(&self, name: &str) -> bool {
        self.ix.structs.get(name).is_some_and(|i| i.field_defaults.values().any(|d| names_any(d, &i.generic_params)))
    }

    fn out_of_line_defaults(&mut self) -> Rc<HashSet<Key>> {
        if let Some(s) = &self.out_of_line_defaults {
            return s.clone();
        }
        // the defaults each default inlines through memberwise constructions
        let mut edges: HashMap<Key, HashSet<Use>> = HashMap::default();
        for (owner, info) in &self.ix.structs {
            for (field, d) in &info.field_defaults {
                edges.insert((owner.clone(), field.clone()), self.default_uses(owner, d));
            }
        }
        // a default is lowered to a function when it can reach itself
        let mut out = HashSet::default();
        // or when it names the struct's generic parameters (`Heap<Entry>(…)`, where the
        // nested `Entry` is `PQ__nested__Entry<Value, Priority>`): they are not in scope
        // where the default would be inlined
        for (owner, info) in &self.ix.structs {
            for (field, d) in &info.field_defaults {
                if names_any(d, &info.generic_params) {
                    out.insert((owner.clone(), field.clone()));
                }
            }
        }
        for (key, start) in &edges {
            let mut seen: HashSet<&Key> = HashSet::default();
            let mut work: Vec<&Use> = start.iter().collect();
            while let Some(u) = work.pop() {
                match u {
                    Use::Unknown => {
                        out.insert(key.clone());
                        break;
                    }
                    Use::Default(k) if k == key => {
                        out.insert(key.clone());
                        break;
                    }
                    Use::Default(k) => {
                        if seen.insert(k)
                            && let Some(next) = edges.get(k)
                        {
                            work.extend(next.iter());
                        }
                    }
                }
            }
        }
        let out = Rc::new(out);
        self.out_of_line_defaults = Some(out.clone());
        out
    }

    /// The defaults `e` (a default of `owner`) inlines: those of each crate struct it constructs
    /// with the memberwise initializer, minus the fields it passes. Closures count: a closure
    /// literal in a default is lowered (and its constructions inlined) along with it.
    fn default_uses(&self, owner: &str, e: &Expr) -> HashSet<Use> {
        let mut out = HashSet::default();
        walk_expr(e, &mut |x| {
            let ExprKind::Call(callee, args) = &x.kind else { return true };
            let target = match &callee.kind {
                ExprKind::SelfType => Some(Target::Struct(owner.to_string())),
                ExprKind::Ident(id, _) => self.struct_named(&id.name).map(Target::Struct),
                ExprKind::ImplicitMember(id) if id.name == "init" => Some(Target::Unknown),
                ExprKind::Member(b, id) if id.name == "init" => match &b.kind {
                    ExprKind::SelfType => Some(Target::Struct(owner.to_string())),
                    ExprKind::Ident(t, _) | ExprKind::Member(_, t) => self.struct_named(&t.name).map(Target::Struct),
                    // `type(of: x).init(…)` and the like
                    _ => Some(Target::Unknown),
                },
                // `Outer.Inner(…)`
                ExprKind::Member(_, id) => self.struct_named(&id.name).map(Target::Struct),
                _ => None,
            };
            match target {
                Some(Target::Struct(t)) => self.memberwise_uses(&t, args, &mut out),
                Some(Target::Unknown) => {
                    out.insert(Use::Unknown);
                }
                None => {}
            }
            true
        });
        out
    }

    /// The defaults a construction `t(args)` inlines, if it uses the memberwise initializer
    /// (the same test as `construct`).
    fn memberwise_uses(&self, t: &str, args: &[Arg], out: &mut HashSet<Use>) {
        let Some(info) = self.ix.structs.get(t) else { return };
        let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
        let explicit = self.ix.inits.get(t).is_some_and(|fs| fs.iter().any(|f| f.labels == labels));
        if !(info.inits.is_empty() || (!info.body_init && !explicit)) {
            return;
        }
        for f in info.field_defaults.keys() {
            if !labels.iter().any(|l| l.as_ref() == Some(f)) {
                out.insert(Use::Default((t.to_string(), f.clone())));
            }
        }
    }

    /// The crate struct `name` names, directly or through a type alias.
    fn struct_named(&self, name: &str) -> Option<String> {
        if self.ix.structs.contains_key(name) {
            return Some(name.to_string());
        }
        let n = crate::index::type_head_name(self.ix.alias_targets.get(name)?)?;
        self.ix.structs.contains_key(&n).then_some(n)
    }
}

/// Does `e` name any of `params` (a type in it, or a name)?
fn names_any(e: &Expr, params: &[String]) -> bool {
    if params.is_empty() {
        return false;
    }
    let dump = format!("{e:?}");
    params.iter().any(|p| dump.contains(&format!("name: {p:?}")))
}
