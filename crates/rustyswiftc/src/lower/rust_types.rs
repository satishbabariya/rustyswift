//! Types of values that come back from Rust std calls, for the common std types.
//!
//! The compiler has no Rust type information, so a value returned by a Rust method is normally of
//! unknown type, and a member read on it is lowered as a getter call. For the std types programs
//! use most (processes, time, files, paths, the collections), the return types of their common
//! methods are listed here: `cmd.output()` is an `Output`, `map.entry(k).or_insert(v)` and
//! `map.get(k)` are (an optional of) the map's value type, `for (k, v) in map.iter()` binds the
//! key and value types. A labeled tuple used as a generic argument (`HashMap<String, (count: Int,
//! bytes: Int)>`) so keeps its labels when its values are read back.
//!
//! A method that returns a Rust `Result` gives its success type only under `try`, as a Swift
//! throwing function does.

use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::Lcx;

fn path_type(segs: &[&str], args: Vec<Type>) -> Type {
    let n = segs.len();
    let segs = segs
        .iter()
        .enumerate()
        .map(|(i, s)| PathSegment { name: Ident { name: s.to_string(), span: Span::DUMMY }, generic_args: if i + 1 == n { args.clone() } else { vec![] } })
        .collect();
    Type { kind: TypeKind::Path(segs), span: Span::DUMMY }
}

fn optional(t: Type) -> Type {
    Type { kind: TypeKind::Optional(Box::new(t)), span: Span::DUMMY }
}

/// The full path of a std type this module knows, by its name.
fn std_path(name: &str) -> Option<&'static [&'static str]> {
    Some(match name {
        "Command" => &["std", "process", "Command"],
        "Output" => &["std", "process", "Output"],
        "ExitStatus" => &["std", "process", "ExitStatus"],
        "Child" => &["std", "process", "Child"],
        "Instant" => &["std", "time", "Instant"],
        "Duration" => &["std", "time", "Duration"],
        "SystemTime" => &["std", "time", "SystemTime"],
        "File" => &["std", "fs", "File"],
        "Metadata" => &["std", "fs", "Metadata"],
        "DirEntry" => &["std", "fs", "DirEntry"],
        "PathBuf" => &["std", "path", "PathBuf"],
        _ => return None,
    })
}

fn std_type(name: &str) -> Option<Type> {
    std_path(name).map(|p| path_type(p, vec![]))
}

/// A std collection's kind, by its name.
fn collection_kind(name: &str) -> Option<&'static str> {
    Some(match name {
        "HashMap" | "BTreeMap" => "map",
        "Vec" | "VecDeque" | "BTreeSet" | "HashSet" | "BinaryHeap" => "seq",
        "Entry" => "entry",
        _ => return None,
    })
}

impl Lcx<'_> {
    /// The name and generic arguments of `t` when it is a Rust type by its path.
    fn rust_type_parts(&self, t: &Type) -> Option<(String, Vec<Type>)> {
        let t = self.norm_ty(t);
        if !self.is_rust_path_type(&t) {
            return None;
        }
        let TypeKind::Path(segs) = &t.kind else { return None };
        let last = segs.last()?;
        Some((last.name.name.clone(), last.generic_args.clone()))
    }

    /// The std type a static call's base names (`Command` after `import std.process.Command`,
    /// `std.process.Command`, `process.Command`).
    fn rust_static_owner(&self, b: &Expr) -> Option<String> {
        if self.is_imported_rust_type(b) {
            let ExprKind::Ident(t, _) = &b.kind else { return None };
            return Some(t.name.clone());
        }
        let p = self.crate_path(b)?;
        let last = &p.last()?.name;
        (p.len() >= 2 && last.starts_with(|c: char| c.is_ascii_uppercase())).then(|| last.clone())
    }

    /// The type of the Rust call `e`, and whether that call returns it in a `Result` (so `try`
    /// gives it); `None` for a call this module does not know.
    pub(super) fn rust_call_type(&self, e: &Expr) -> Option<(Type, bool)> {
        let ExprKind::Call(callee, _) = &e.kind else { return None };
        // a free function by its path: `fs.metadata(p)`, `std.env.temp_dir()`
        if let Some(p) = self.crate_path(callee)
            && p.len() >= 3
        {
            let names: Vec<&str> = p.iter().map(|i| i.name.as_str()).collect();
            let r = match names.as_slice() {
                ["std", "fs", "metadata" | "symlink_metadata"] => ("Metadata", true),
                ["std", "env", "temp_dir"] => ("PathBuf", false),
                ["std", "env", "current_dir"] => ("PathBuf", true),
                _ => {
                    // `Command.new(p)` by its path
                    let owner = names[names.len() - 2];
                    if owner.starts_with(|c: char| c.is_ascii_uppercase()) {
                        return self.rust_static_type(owner, names[names.len() - 1]);
                    }
                    return None;
                }
            };
            return Some((std_type(r.0)?, r.1));
        }
        let ExprKind::Member(b, m) = &callee.kind else { return None };
        let m = m.name.as_str();
        if let Some(owner) = self.rust_static_owner(b) {
            return self.rust_static_type(&owner, m);
        }
        let (name, args) = self.rust_type_parts(&self.type_of(b)?)?;
        let simple = |n: &str, fallible: bool| std_type(n).map(|t| (t, fallible));
        match (name.as_str(), m) {
            ("Command", "arg" | "args" | "env" | "envs" | "env_remove" | "env_clear" | "current_dir" | "stdin" | "stdout" | "stderr") => simple("Command", false),
            ("Command", "output") | ("Child", "wait_with_output") => simple("Output", true),
            ("Command", "status") | ("Child", "wait") => simple("ExitStatus", true),
            ("Command", "spawn") => simple("Child", true),
            ("Instant", "elapsed" | "duration_since" | "saturating_duration_since") => simple("Duration", false),
            ("Duration", "max" | "min" | "saturating_add" | "saturating_sub" | "saturating_mul" | "mul_f64" | "div_f64" | "abs_diff") => simple("Duration", false),
            ("File" | "DirEntry", "metadata") => simple("Metadata", true),
            ("DirEntry", "path") => simple("PathBuf", false),
            ("PathBuf" | "Path", "join" | "with_extension" | "with_file_name" | "to_path_buf") => simple("PathBuf", false),
            _ => {
                let kind = collection_kind(&name)?;
                match (kind, m, args.as_slice()) {
                    ("map", "get" | "get_mut" | "remove" | "insert", [_, v]) => Some((optional(v.clone()), false)),
                    ("map", "entry", [k, v]) => {
                        let module = if name == "BTreeMap" { "btree_map" } else { "hash_map" };
                        Some((path_type(&["std", "collections", module, "Entry"], vec![k.clone(), v.clone()]), false))
                    }
                    ("entry", "or_insert" | "or_insert_with" | "or_default" | "or_insert_with_key", [_, v]) => Some((v.clone(), false)),
                    ("seq", "get" | "get_mut" | "first" | "last" | "pop" | "pop_front" | "pop_back" | "pop_first" | "pop_last" | "peek" | "front" | "back", [t]) => Some((optional(t.clone()), false)),
                    _ => None,
                }
            }
        }
    }

    fn rust_static_type(&self, owner: &str, m: &str) -> Option<(Type, bool)> {
        let r = match (owner, m) {
            ("Command", "new") => ("Command", false),
            ("Instant", "now") => ("Instant", false),
            ("SystemTime", "now") => ("SystemTime", false),
            ("Duration", "from_secs" | "from_millis" | "from_micros" | "from_nanos" | "from_secs_f64" | "from_secs_f32" | "new") => ("Duration", false),
            ("File", "open" | "create" | "create_new") => ("File", true),
            ("PathBuf", "from" | "new") => ("PathBuf", false),
            _ => return None,
        };
        Some((std_type(r.0)?, r.1))
    }

    /// The type of a public field of a std value (`out.status`).
    pub(super) fn rust_field_type(&self, base: &Expr, field: &str) -> Option<Type> {
        let (name, _) = self.rust_type_parts(&self.type_of(base)?)?;
        match (name.as_str(), field) {
            ("Output", "status") => std_type("ExitStatus"),
            _ => None,
        }
    }

    /// The element type of `for x in seq` over a std collection or one of its iterators.
    pub(super) fn rust_elem_type(&self, seq: &Expr) -> Option<Type> {
        let pair = |k: &Type, v: &Type| Type { kind: TypeKind::Tuple(vec![k.clone(), v.clone()], vec![]), span: Span::DUMMY };
        let (recv, m) = match &seq.kind {
            ExprKind::Call(c, args) if args.is_empty() && let ExprKind::Member(b, m) = &c.kind => (&**b, Some(m.name.as_str())),
            _ => (seq, None),
        };
        let (name, args) = self.rust_type_parts(&self.type_of(recv)?)?;
        match (collection_kind(&name)?, m, args.as_slice()) {
            ("map", None | Some("iter" | "iter_mut" | "into_iter" | "drain"), [k, v]) => Some(pair(k, v)),
            ("map", Some("keys" | "into_keys"), [k, _]) => Some(k.clone()),
            ("map", Some("values" | "values_mut" | "into_values"), [_, v]) => Some(v.clone()),
            ("seq", None | Some("iter" | "iter_mut" | "into_iter" | "drain" | "into_sorted_vec"), [t]) => Some(t.clone()),
            _ => None,
        }
    }
}
