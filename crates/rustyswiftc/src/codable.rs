//! `Codable`, `Encodable` and `Decodable` through serde (`docs/design/decisions/codable.md`).
//!
//! When the package depends on serde, a struct or enum that conforms (in its declaration or in an
//! extension) gets serde's derives, written as the attributes a program would write itself:
//!
//! ```swift
//! @derive(serde.Serialize, serde.Deserialize)
//! struct User {
//!     @serde(rename: "user_name") var userName: String            // `CodingKeys`
//!     @serde(skip_serializing_if: "Option::is_none") var email: String?
//!     @_codableDefault(skip) var cache: Int = 0                    // not in `CodingKeys`
//!     static func __ts_codable_default_cache() -> Int { return 0 }
//! }
//! ```
//!
//! A struct's `CodingKeys` enum is read here and dropped. A raw-value enum is marked
//! `@_codableRawValue(Serialize, Deserialize)`; the lowering gives it impls that go through its
//! raw value, as Swift encodes it. `@_codableDefault` becomes `#[serde(skip, default = "…")]`
//! in the lowering, which knows the type's Rust name. Without serde, `Codable` stays a marker.

use rustyswift_syntax::Diagnostic;
use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use crate::fx::HashMap;
use crate::module::Unit;

/// `@_codableRawValue(Serialize, Deserialize)` on a raw-value enum (`lower/item.rs`).
pub const RAW_VALUE_ATTR: &str = "_codableRawValue";
/// `@_codableDefault(skip)` (or `skip_deserializing`) on a stored property that decoding fills
/// from its default value, through `default_fn` (`lower/item.rs`).
pub const DEFAULT_ATTR: &str = "_codableDefault";

/// The static function that returns a stored property's default value, for serde.
pub fn default_fn(prop: &str) -> String {
    format!("__ts_codable_default_{prop}")
}

/// What a type's conformances ask for.
#[derive(Clone, Copy, Default, PartialEq)]
struct Coding {
    enc: bool,
    dec: bool,
}

impl Coding {
    fn any(self) -> bool {
        self.enc || self.dec
    }
    fn or(self, o: Coding) -> Coding {
        Coding { enc: self.enc || o.enc, dec: self.dec || o.dec }
    }
    /// The protocol Swift names in "does not conform" errors.
    fn protocol(self) -> &'static str {
        if self.dec { "Decodable" } else { "Encodable" }
    }
}

/// The coding protocols among `inherits` (`Codable`, `Encodable & Decodable`, …), unless the
/// program declares its own protocol of that name.
fn coding_of(inherits: &[Type], own: &[String]) -> Coding {
    let mut c = Coding::default();
    for t in inherits {
        let names: Vec<&str> = match &t.kind {
            TypeKind::Path(segs) => segs.last().map(|s| s.name.name.as_str()).into_iter().collect(),
            TypeKind::Composition(ts) => ts.iter().filter_map(|t| if let TypeKind::Path(s) = &t.kind { s.last().map(|s| s.name.name.as_str()) } else { None }).collect(),
            _ => vec![],
        };
        for n in names {
            if own.iter().any(|o| o == n) {
                continue;
            }
            match n {
                "Codable" => c = c.or(Coding { enc: true, dec: true }),
                "Encodable" => c.enc = true,
                "Decodable" => c.dec = true,
                _ => {}
            }
        }
    }
    c
}

fn type_path(t: &Type) -> Option<String> {
    match &t.kind {
        TypeKind::Path(segs) => Some(segs.iter().map(|s| s.name.name.as_str()).collect::<Vec<_>>().join(".")),
        _ => None,
    }
}

pub fn desugar(units: &mut [Unit], serde: bool) -> Vec<Diagnostic> {
    let mut diags = vec![];
    // a program's own protocol named `Codable` is just that protocol
    let own: Vec<String> = units
        .iter()
        .flat_map(|u| u.file.items.iter())
        .filter_map(|it| match &it.kind {
            ItemKind::Protocol(p) if matches!(p.name.name.as_str(), "Codable" | "Encodable" | "Decodable" | "CodingKey") => Some(p.name.name.clone()),
            _ => None,
        })
        .collect();
    // conformances added by extensions (`extension Point: Codable {}`), by the extended type's path
    let mut by_ext: HashMap<String, Coding> = HashMap::default();
    for u in units.iter() {
        collect_extensions(&u.file.items, &own, &mut by_ext);
    }
    if serde {
        // the program's own types, and what each is coded as (`None`: two of one name)
        let mut known: HashMap<String, Option<Coding>> = HashMap::default();
        for u in units.iter() {
            collect_types(&u.file.items, "", &by_ext, &own, &mut known);
        }
        for u in units.iter() {
            check_fields(&u.file.items, "", &by_ext, &own, &known, &mut diags);
        }
    }
    for u in units.iter_mut() {
        visit(&mut u.file.items, "", &by_ext, &own, serde, &mut diags);
    }
    diags
}

/// What a declared type is coded as: its conformances, and the serde derives it writes.
fn declared_coding(attrs: &[Attribute], inherits: &[Type], path: &str, name: &str, by_ext: &HashMap<String, Coding>, own: &[String]) -> Coding {
    let derived = |t: &str| attrs.iter().filter(|a| a.path.len() == 1 && a.name.name == "derive").flat_map(|a| a.meta.iter().flatten()).any(|m| matches!(m, AttrArg::Path(p) if p.last().is_some_and(|l| l.name == t)));
    coding_of(inherits, own).or(ext_coding(by_ext, path, name)).or(Coding { enc: derived("Serialize"), dec: derived("Deserialize") })
}

fn collect_types(items: &[Item], prefix: &str, by_ext: &HashMap<String, Coding>, own: &[String], out: &mut HashMap<String, Option<Coding>>) {
    for it in items {
        let (name, inherits, members) = match &it.kind {
            ItemKind::Struct(d) | ItemKind::Class(d) => (&d.name, &d.inherits, &d.members),
            ItemKind::Enum(d) => (&d.name, &d.inherits, &d.members),
            ItemKind::Extension(x) => {
                if let Some(p) = type_path(&x.ty) {
                    collect_types(&x.members, &format!("{p}."), by_ext, own, out);
                }
                continue;
            }
            _ => continue,
        };
        let path = format!("{prefix}{}", name.name);
        let c = declared_coding(&it.attrs, inherits, &path, &name.name, by_ext, own);
        out.entry(name.name.clone()).and_modify(|e| *e = None).or_insert(Some(c));
        collect_types(members, &format!("{path}."), by_ext, own, out);
    }
}

/// The program's own types that `t` stores (through optionals, arrays, dictionaries and tuples).
fn stored_types<'t>(t: &'t Type, out: &mut Vec<&'t str>) {
    match &t.kind {
        TypeKind::Path(segs) => {
            if let Some(s) = segs.last() {
                out.push(s.name.name.as_str());
            }
            for s in segs {
                s.generic_args.iter().for_each(|a| stored_types(a, out));
            }
        }
        TypeKind::Array(e) | TypeKind::Optional(e) => stored_types(e, out),
        TypeKind::Dictionary(k, v) => {
            stored_types(k, out);
            stored_types(v, out);
        }
        TypeKind::Tuple(ts, _) => ts.iter().for_each(|t| stored_types(t, out)),
        _ => {}
    }
}

/// A coded type's stored property (or payload) of a type of the program's own that is not coded
/// itself: Swift's error, before serde's derive reports it in Rust's terms.
fn check_fields(items: &[Item], prefix: &str, by_ext: &HashMap<String, Coding>, own: &[String], known: &HashMap<String, Option<Coding>>, diags: &mut Vec<Diagnostic>) {
    for it in items {
        let (name, inherits, members, generics) = match &it.kind {
            ItemKind::Struct(d) => (&d.name, &d.inherits, &d.members, &d.generics),
            ItemKind::Enum(d) => (&d.name, &d.inherits, &d.members, &d.generics),
            ItemKind::Extension(x) => {
                if let Some(p) = type_path(&x.ty) {
                    check_fields(&x.members, &format!("{p}."), by_ext, own, known, diags);
                }
                continue;
            }
            _ => continue,
        };
        let path = format!("{prefix}{}", name.name);
        let c = coding_of(inherits, own).or(ext_coding(by_ext, &path, &name.name));
        if c.any() {
            let mut fields: Vec<(&Type, Span)> = members
                .iter()
                .filter(|m| !m.mods.is_static)
                .filter_map(|m| match &m.kind {
                    ItemKind::Var(v) if v.getter.is_none() => v.ty.as_ref().map(|t| (t, m.span)),
                    _ => None,
                })
                .collect();
            if let ItemKind::Enum(e) = &it.kind {
                fields.extend(e.cases.iter().flat_map(|c| c.payload.iter().flatten().map(move |p| (&p.ty, c.span))));
            }
            'fields: for (t, sp) in fields {
                let mut names = vec![];
                stored_types(t, &mut names);
                for n in names {
                    if generics.params.iter().any(|g| g.name.name == n) {
                        continue;
                    }
                    let Some(Some(fc)) = known.get(n) else { continue };
                    for (need, have, proto) in [(c.enc, fc.enc, "Encodable"), (c.dec, fc.dec, "Decodable")] {
                        if need && !have {
                            diags.push(
                                Diagnostic::error(sp, format!("type '{}' does not conform to protocol '{proto}'", name.name))
                                    .with_note(format!("cannot automatically synthesize '{proto}' because '{n}' does not conform to '{proto}'")),
                            );
                            continue 'fields;
                        }
                    }
                }
            }
        }
        check_fields(members, &format!("{path}."), by_ext, own, known, diags);
    }
}

fn collect_extensions(items: &[Item], own: &[String], out: &mut HashMap<String, Coding>) {
    for it in items {
        match &it.kind {
            ItemKind::Extension(x) => {
                let c = coding_of(&x.inherits, own);
                if c.any()
                    && let Some(p) = type_path(&x.ty)
                {
                    let e = out.entry(p).or_default();
                    *e = e.or(c);
                }
                collect_extensions(&x.members, own, out);
            }
            ItemKind::Struct(d) | ItemKind::Class(d) => collect_extensions(&d.members, own, out),
            ItemKind::Enum(d) => collect_extensions(&d.members, own, out),
            _ => {}
        }
    }
}

/// The type a conformance by extension names: `Outer.Inner` for a nested type, also when the
/// extension names it by its last segment only from inside `Outer`.
fn ext_coding(by_ext: &HashMap<String, Coding>, path: &str, name: &str) -> Coding {
    by_ext.get(path).copied().unwrap_or_default().or(if path != name { by_ext.get(name).copied().unwrap_or_default() } else { Coding::default() })
}

fn visit(items: &mut [Item], prefix: &str, by_ext: &HashMap<String, Coding>, own: &[String], serde: bool, diags: &mut Vec<Diagnostic>) {
    for it in items.iter_mut() {
        let span = it.span;
        match &mut it.kind {
            ItemKind::Struct(_) | ItemKind::Class(_) => {
                let is_class = matches!(it.kind, ItemKind::Class(_));
                let (ItemKind::Struct(d) | ItemKind::Class(d)) = &mut it.kind else { unreachable!() };
                let path = format!("{prefix}{}", d.name.name);
                let c = coding_of(&d.inherits, own).or(ext_coding(by_ext, &path, &d.name.name));
                if c.any() {
                    check_custom(&d.members, &d.name.name, diags);
                    if is_class {
                        if serde {
                            diags.push(
                                Diagnostic::error(d.name.span, format!("class '{}' cannot conform to '{}' in rustyswift yet", d.name.name, if c.enc && c.dec { "Codable" } else { c.protocol() }))
                                    .with_note("serde's derives work on structs and enums: make it a struct"),
                            );
                        }
                    } else {
                        let derives = coded_struct(d, c, serde, diags);
                        add_derives(&mut it.attrs, derives, span);
                    }
                }
                let (ItemKind::Struct(d) | ItemKind::Class(d)) = &mut it.kind else { unreachable!() };
                visit(&mut d.members, &format!("{path}."), by_ext, own, serde, diags);
            }
            ItemKind::Enum(d) => {
                let path = format!("{prefix}{}", d.name.name);
                let c = coding_of(&d.inherits, own).or(ext_coding(by_ext, &path, &d.name.name));
                if c.any() {
                    check_custom(&d.members, &d.name.name, diags);
                    if let Some(k) = d.members.iter().find(|m| matches!(&m.kind, ItemKind::Enum(e) if e.name.name == "CodingKeys")) {
                        diags.push(Diagnostic::error(k.span, "`CodingKeys` of an enum are not supported").with_note("rename the cases with `@serde(rename: \"…\")` instead"));
                    }
                    if serde {
                        if is_raw_value_enum(d) {
                            if !d.generics.params.is_empty() {
                                diags.push(Diagnostic::error(d.name.span, format!("a generic raw-value enum cannot conform to '{}' in rustyswift yet", c.protocol())));
                            } else {
                                let mut args = vec![];
                                if c.enc {
                                    args.push(AttrArg::Path(vec![Ident { name: "Serialize".into(), span }]));
                                }
                                if c.dec {
                                    args.push(AttrArg::Path(vec![Ident { name: "Deserialize".into(), span }]));
                                }
                                it.attrs.push(attr(RAW_VALUE_ATTR, args, span));
                            }
                        } else {
                            add_derives(&mut it.attrs, c, span);
                        }
                    }
                }
                let ItemKind::Enum(d) = &mut it.kind else { unreachable!() };
                visit(&mut d.members, &format!("{path}."), by_ext, own, serde, diags);
            }
            ItemKind::Extension(x) => {
                let Some(p) = type_path(&x.ty) else { continue };
                let name = p.rsplit('.').next().unwrap_or(&p).to_string();
                if ext_coding(by_ext, &p, &name).any() || ext_coding(by_ext, &format!("{prefix}{p}"), &name).any() {
                    check_custom(&x.members, &name, diags);
                }
                visit(&mut x.members, &format!("{p}."), by_ext, own, serde, diags);
            }
            _ => {}
        }
    }
}

/// Is `d` an enum with a raw type (`enum Color: String`) and no payloads?
fn is_raw_value_enum(d: &EnumDecl) -> bool {
    let raw = d.inherits.first().and_then(|t| match &t.kind {
        TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() => Some(segs[0].name.name.as_str()),
        _ => None,
    });
    matches!(
        raw,
        Some("String" | "Character" | "Int" | "Int8" | "Int16" | "Int32" | "Int64" | "UInt" | "UInt8" | "UInt16" | "UInt32" | "UInt64" | "Double" | "Float")
    ) && d.cases.iter().all(|c| c.payload.is_none())
}

/// A custom `encode(to:)` or `init(from:)`: not supported (Swift's `Encoder` API is not cloned).
fn check_custom(members: &[Item], ty: &str, diags: &mut Vec<Diagnostic>) {
    for m in members {
        let (what, proto, rust) = match &m.kind {
            ItemKind::Func(f) if f.name.name == "encode" && f.params.len() == 1 && f.params[0].label.as_ref().is_some_and(|l| l.name == "to") => ("encode(to:)", "Encodable", "serde::Serialize"),
            ItemKind::Init(i) if i.params.len() == 1 && i.params[0].label.as_ref().is_some_and(|l| l.name == "from") => ("init(from:)", "Decodable", "serde::Deserialize"),
            _ => continue,
        };
        diags.push(
            Diagnostic::error(m.span, format!("custom `{what}` of '{ty}' is not supported: rustyswift synthesizes `{proto}` with serde"))
                .with_note(format!("rename, skip or default properties with `@serde(…)` attributes, or implement `{rust}` in Rust")),
        );
    }
}

fn attr(name: &str, args: Vec<AttrArg>, span: Span) -> Attribute {
    let id = Ident { name: name.into(), span };
    Attribute { name: id.clone(), path: vec![id], args: vec![], meta: Some(args), call_args: None, generic_args: vec![], span }
}

fn str_arg(label: &str, value: &str, span: Span) -> AttrArg {
    AttrArg::Labeled(Ident { name: label.into(), span }, Box::new(AttrArg::Lit(AttrLit { kind: AttrLitKind::Str(value.into()), span })))
}

/// `@derive(serde.Serialize, serde.Deserialize)`, without the derives the type already writes.
fn add_derives(attrs: &mut Vec<Attribute>, c: Coding, span: Span) {
    let written: Vec<String> = attrs
        .iter()
        .filter(|a| a.path.len() == 1 && a.name.name == "derive")
        .flat_map(|a| a.meta.iter().flatten())
        .filter_map(|m| if let AttrArg::Path(p) = m { p.last().map(|i| i.name.clone()) } else { None })
        .collect();
    let mut args = vec![];
    for (want, name) in [(c.enc, "Serialize"), (c.dec, "Deserialize")] {
        if want && !written.iter().any(|w| w == name) {
            args.push(AttrArg::Path(vec![Ident { name: "serde".into(), span }, Ident { name: name.into(), span }]));
        }
    }
    if !args.is_empty() {
        attrs.push(attr("derive", args, span));
    }
}

/// Does the property already say how serde treats it (`@serde(skip_serializing_if: …)`)?
fn has_serde_arg(attrs: &[Attribute], label: &str) -> bool {
    attrs.iter().filter(|a| a.path.len() == 1 && a.name.name == "serde").flat_map(|a| a.meta.iter().flatten()).any(|m| match m {
        AttrArg::Labeled(l, _) => l.name == label,
        AttrArg::Path(p) => p.len() == 1 && p[0].name == label,
        _ => false,
    })
}

/// A coded struct's members: `CodingKeys` renames and skips, optionals, defaults. Returns the
/// derives it needs (none without serde).
fn coded_struct(d: &mut StructDecl, c: Coding, serde: bool, diags: &mut Vec<Diagnostic>) -> Coding {
    let ck = d.members.iter().position(|m| matches!(&m.kind, ItemKind::Enum(e) if e.name.name == "CodingKeys"));
    if !serde {
        if let Some(i) = ck {
            diags.push(Diagnostic::error(d.members[i].span, "`CodingKeys` needs serde: add serde to the package's dependencies").with_note("without serde, `Codable` is only a marker in rustyswift"));
        }
        return Coding::default();
    }
    // the coding keys: property name → key
    let mut keys: Option<Vec<(String, String, Span)>> = None;
    if let Some(i) = ck {
        let k = d.members.remove(i);
        let ItemKind::Enum(e) = &k.kind else { unreachable!() };
        let raw = e.inherits.iter().filter_map(type_path).find(|p| p != "CodingKey");
        let mut ks = vec![];
        if let Some(r) = raw.as_ref().filter(|r| *r != "String") {
            // (the properties are then coded by their names: no errors that follow from this one)
            diags.push(Diagnostic::error(k.span, format!("`CodingKeys` with `{r}` raw values are not supported")).with_note("give the keys `String` raw values"));
            return c;
        }
        for case in &e.cases {
            if case.payload.is_some() {
                diags.push(Diagnostic::error(case.span, "a `CodingKeys` case cannot have a payload"));
                continue;
            }
            let key = match case.raw_value.as_ref().map(|v| &v.kind) {
                None => case.name.name.clone(),
                Some(ExprKind::Str(parts)) if parts.iter().all(|p| matches!(p, StrPart::Lit(_))) => parts.iter().map(|p| if let StrPart::Lit(s) = p { s.as_str() } else { "" }).collect(),
                Some(_) => {
                    diags.push(Diagnostic::error(case.span, "a `CodingKeys` raw value must be a string literal"));
                    continue;
                }
            };
            ks.push((case.name.name.clone(), key, case.span));
        }
        keys = Some(ks);
    }
    let stored: Vec<String> = d
        .members
        .iter()
        .filter(|m| !m.mods.is_static)
        .filter_map(|m| match &m.kind {
            ItemKind::Var(v) if v.getter.is_none() => Some(crate::index::stored_names(&v.pattern, v.ty.as_ref())),
            _ => None,
        })
        .flatten()
        .map(|(n, _)| n)
        .collect();
    if let Some(ks) = &keys {
        for (name, _, sp) in ks {
            if !stored.contains(name) {
                diags.push(
                    Diagnostic::error(*sp, format!("type '{}' does not conform to protocol '{}'", d.name.name, c.protocol()))
                        .with_note(format!("CodingKey case '{name}' does not match any stored properties")),
                );
            }
        }
    }
    let mut defaults = vec![];
    for m in d.members.iter_mut() {
        if m.mods.is_static {
            continue;
        }
        let ItemKind::Var(v) = &m.kind else { continue };
        if v.getter.is_some() {
            continue;
        }
        let names = crate::index::stored_names(&v.pattern, v.ty.as_ref());
        let [(name, ty)] = names.as_slice() else { continue };
        let span = m.span;
        let key = match &keys {
            None => Some(name.clone()),
            Some(ks) => ks.iter().find(|(n, _, _)| n == name).map(|(_, k, _)| k.clone()),
        };
        // a `let` with a value is encoded but not decoded, as in Swift
        let fixed = v.is_let && v.init.is_some();
        match key {
            Some(key) => {
                if key != *name && !has_serde_arg(&m.attrs, "rename") {
                    m.attrs.push(attr("serde", vec![str_arg("rename", &key, span)], span));
                }
                if c.enc && matches!(ty.as_ref().map(|t| &t.kind), Some(TypeKind::Optional(_))) && !has_serde_arg(&m.attrs, "skip_serializing_if") && !has_serde_arg(&m.attrs, "skip") {
                    m.attrs.push(attr("serde", vec![str_arg("skip_serializing_if", "Option::is_none", span)], span));
                }
                if c.dec && fixed {
                    defaults.push((name.clone(), "skip_deserializing", span));
                }
            }
            None if !c.dec => m.attrs.push(attr("serde", vec![AttrArg::Path(vec![Ident { name: "skip".into(), span }])], span)),
            None if v.init.is_some() => defaults.push((name.clone(), "skip", span)),
            None => diags.push(
                Diagnostic::error(span, format!("type '{}' does not conform to protocol 'Decodable'", d.name.name))
                    .with_note(format!("cannot automatically synthesize 'Decodable' because '{name}' does not have a matching CodingKey and does not have a default value")),
            ),
        }
    }
    // each default value becomes a static function serde calls
    for (name, how, span) in defaults {
        let Some(m) = d.members.iter_mut().find(|m| matches!(&m.kind, ItemKind::Var(v) if !m.mods.is_static && crate::index::stored_names(&v.pattern, v.ty.as_ref()).first().is_some_and(|(n, _)| *n == name))) else { continue };
        let ItemKind::Var(v) = &m.kind else { unreachable!() };
        let init = v.init.clone().expect("a default value");
        let ty = crate::index::stored_names(&v.pattern, v.ty.as_ref()).remove(0).1.or_else(|| crate::lazy_props::literal_type(&init));
        let Some(ty) = ty else {
            diags.push(Diagnostic::error(span, format!("give '{name}' a type annotation: its default value is what decoding uses")));
            continue;
        };
        m.attrs.push(attr(DEFAULT_ATTR, vec![AttrArg::Path(vec![Ident { name: how.into(), span }])], span));
        let body = Block { stmts: vec![Stmt { kind: StmtKind::Return(Some(init)), span }], span };
        let f = FuncDecl { name: Ident { name: default_fn(&name), span }, generics: Generics::default(), params: vec![], effects: Effects::default(), ret: Some(ty), body: Some(body) };
        let mods = Modifiers { is_static: true, ..Default::default() };
        d.members.push(Item { attrs: vec![], vis: Visibility::Default, mods, kind: ItemKind::Func(f), span });
    }
    c
}
