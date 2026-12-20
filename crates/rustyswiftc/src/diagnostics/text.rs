//! Pure string rewriting from Rust spellings to rustyswift (Swift) spellings.
//!
//! rustc hands diagnostics to the emitter with types already rendered as text
//! (`std::vec::Vec<i64>`), so this is string surgery: code inside backticks is
//! tokenized and re-parsed as a Rust type/path where possible and printed back in
//! Swift form; anything that does not parse is passed through token by token, with
//! identifiers demangled. A few whole phrases of prose are rewritten afterwards.

/// Rewrite a whole diagnostic message: code spans (`` `…` ``) get [`rewrite_code`],
/// then Rust-specific prose is rephrased.
pub fn rewrite_message(msg: &str) -> String {
    // "the trait `P` is not implemented for `T`\n  but trait `Q` is implemented for it": each line
    if let Some((first, more)) = msg.split_once('\n')
        && first.starts_with("the trait `")
        && first.contains("` is not implemented for ")
        // (an operator's two lines are said together, `rewrite_operator_traits`)
        && !first.contains("`__TsOp_")
    {
        let more = match more.trim_start().strip_prefix("but trait `").and_then(|r| r.strip_suffix("` is implemented for it")) {
            Some(q) => format!("but it conforms to protocol `{q}`"),
            None => more.to_string(),
        };
        return format!("{}\n{}", rewrite_message(first), rewrite_message(&more));
    }
    // "cannot find macro `nosuch` in this scope": called as `#nosuch(…)` (#427)
    if let Some(rest) = msg.strip_prefix("cannot find macro `")
        && let Some((name, tail)) = rest.split_once('`')
    {
        return format!("cannot find Rust macro `#{name}`{tail}");
    }
    // `&str` reads as `String` (a string literal's type), which makes "expected `&str`, found
    // `String`" say "expected `String`, found `String`": there, a `&str` is a borrowed string
    let fixed;
    let msg = if let Some((a, b)) = expected_found(msg)
        && a != b
        && rewrite_code(a) == rewrite_code(b)
    {
        fixed = msg.replace("`&'static str`", "`&String`").replace("`&str`", "`&String`");
        fixed.as_str()
    } else {
        msg
    };
    let mut out = String::with_capacity(msg.len());
    let mut rest = msg;
    while let Some(open) = rest.find('`') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('`') {
            Some(close) => {
                out.push('`');
                let code = &after[..close];
                // a pattern not covered by a `switch` over an optional: `.some(E.b)` (#317)
                match code.strip_prefix("Some(").and_then(|r| r.strip_suffix(')')) {
                    Some(inner) if after[close + 1..].starts_with(" not covered") || after[close + 1..].starts_with(" and ") => {
                        out.push_str(&format!(".some({})", rewrite_code(inner)));
                    }
                    // "cannot find type `HashMap` in this scope": the name as the program wrote
                    // it, not the core type the Rust one stands for (`Dictionary`, #427)
                    _ if (out.ends_with("cannot find type `") || out.ends_with("undeclared type `"))
                        && !code.is_empty()
                        && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') =>
                    {
                        out.push_str(code);
                    }
                    // "the trait `P` is not implemented for `X`": `X` is a type
                    _ if out.ends_with("implemented for `") => {
                        let old = TYPE_SUBJECT.with(|f| f.replace(true));
                        out.push_str(&rewrite_code(code));
                        TYPE_SUBJECT.with(|f| f.set(old));
                    }
                    _ => out.push_str(&rewrite_code(code)),
                }
                out.push('`');
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    rewrite_conformance(&rewrite_extension_traits(&rewrite_operator_traits(&rewrite_prose(&out))))
}

/// A conformance's errors in Swift's words, once operator traits were named
/// (`rewrite_operator_traits`): "conflicting implementations of trait `P` for type `T`" (E0119)
/// is "redundant conformance of `T` to protocol `P`"; "cannot find trait `P` in this scope"
/// (E0405) is Swift's "cannot find type `P` in scope".
fn rewrite_conformance(s: &str) -> String {
    if let Some(rest) = s.strip_prefix("conflicting implementations of trait `")
        && let Some((p, rest)) = rest.split_once('`')
        && let Some(t) = rest.strip_prefix(" for type `").and_then(|r| r.strip_suffix('`'))
    {
        return format!("redundant conformance of `{t}` to protocol `{p}`");
    }
    if let Some(t) = s.strip_prefix("conflicting implementation for `").and_then(|r| r.strip_suffix('`')) {
        return format!("redundant conformance of `{t}`");
    }
    if let Some(rest) = s.strip_prefix("cannot find trait `")
        && let Some(p) = rest.strip_suffix("` in this scope")
    {
        return format!("cannot find type `{p}` in scope");
    }
    if s == "type in trait" {
        return "the type the protocol requires".to_string();
    }
    s.to_string()
}

/// An extension's members are a trait `__Ext_String_1` (`__CoreExt_Array_3` in the core
/// library): "candidate #1 is defined in an impl of the trait `__Ext_String_1` for the type
/// `String`" is "candidate #1 is defined in an extension of `String`".
fn rewrite_extension_traits(s: &str) -> String {
    const MARK: &str = " is defined in an impl of the trait `";
    let Some(at) = s.find(MARK) else { return s.to_string() };
    let rest = &s[at + MARK.len()..];
    let Some((tr, rest)) = rest.split_once('`') else { return s.to_string() };
    let Some(ty) = rest.strip_prefix(" for the type `").and_then(|r| r.split('`').next()) else { return s.to_string() };
    let tail = &rest[" for the type `".len() + ty.len() + 1..];
    // (a protocol's: "is declared in the conformance of `Sq` to protocol `Shape`")
    if !(tr.starts_with("__Ext_") || tr.starts_with("__CoreExt_")) {
        return format!("{} is declared in the conformance of `{ty}` to protocol `{tr}`{tail}", &s[..at]);
    }
    format!("{} is defined in an extension of `{ty}`{tail}", &s[..at])
}

/// The operator a runtime operator trait's method stands for: `add` → `+`, `add_assign` → `+=`
/// (`lower/item.rs`, `operator_trait`).
fn operator_of_method(m: &str) -> Option<String> {
    let (base, assign) = match m.strip_suffix("_assign") {
        Some(b) => (b, true),
        None => (m, false),
    };
    let op = match base {
        "add" => "+",
        "sub" | "neg" => "-",
        "mul" => "*",
        "div" => "/",
        "rem" => "%",
        "bitand" => "&",
        "bitor" => "|",
        "bitxor" => "^",
        "shl" => "<<",
        "shr" => ">>",
        "not" => "!",
        "eq" => "==",
        "lt" | "partial_cmp" => "<",
        _ => return None,
    };
    Some(if assign { format!("{op}=") } else { op.to_string() })
}

/// A class operator is a crate-local trait `__TsOp_add` (`lower/class.rs`): rustc's
/// "type `A` does not conform to protocol `__TsOp_add<B>`" is Swift's "binary operator '+'
/// cannot be applied to operands of type 'A' and 'B'".
fn rewrite_operator_traits(s: &str) -> String {
    const MARK: &str = "`__TsOp_";
    let Some(at) = s.find(MARK) else { return s.to_string() };
    let rest = &s[at + MARK.len()..];
    let Some(close) = rest.find('`') else { return s.to_string() };
    let inner = &rest[..close];
    let (method, arg) = match inner.split_once('<') {
        Some((m, a)) => (m, a.strip_suffix('>').unwrap_or(a)),
        None => (inner, "_"),
    };
    let Some(op) = operator_of_method(method) else { return s.to_string() };
    let tail = rewrite_operator_traits(&rest[close + 1..]);
    let head = &s[..at];
    // "type `A` does not conform to protocol `__TsOp_add<B>`"
    if let Some(h) = head.strip_suffix(" does not conform to protocol ")
        && let Some(t) = h.rfind("type `")
        && let Some(lhs) = h[t + 6..].strip_suffix('`')
    {
        let what = if arg == "_" || arg.is_empty() {
            format!("an operand of type `{lhs}`")
        } else {
            format!("operands of type `{lhs}` and `{arg}`")
        };
        let kind = if op.ends_with('=') && !matches!(op.as_str(), "==" | "<=" | ">=") { "operator" } else { "binary operator" };
        return format!("{}{kind} `{op}` cannot be applied to {what}{tail}", &h[..t]);
    }
    // "conflicting implementations of trait `__TsOp_add_assign<Money>` for type `Money`"
    if let Some(h) = head.strip_suffix("conflicting implementations of trait ") {
        return format!("{h}invalid redeclaration of operator `{op}`{tail}");
    }
    format!("{head}operator `{op}`{tail}")
}

/// Text that still names something the lowering generated: a runtime path
/// (`rustyswift_rt::Character`), an extension or operator trait (`__CoreExt_Array_92`,
/// `__TsOp_add`) or a generated local (`__p6`). Notes and suggestions that do are Rust
/// detail; an error says it in Swift terms instead.
pub fn has_generated_name(s: &str) -> bool {
    if s.contains("rustyswift_rt::") || s.contains("rustyswift_core::") {
        return true;
    }
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    // (a name the diagnostics demangle, `ts_count` or `__dollar0`, reads as its source name)
    s.split(|c: char| !is_ident(c)).any(|w| {
        let generated = w.strip_prefix("__").is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphanumeric())) || w.strip_prefix("ts_").is_some_and(|r| !r.is_empty());
        generated && {
            let d = demangle(w);
            d.starts_with("__") || d.starts_with("ts_")
        }
    })
}

/// The two types of "expected `A`, found `B`".
fn expected_found(msg: &str) -> Option<(&str, &str)> {
    let rest = &msg[msg.find("expected `")? + "expected `".len()..];
    let (a, rest) = rest.split_once('`')?;
    let rest = &rest[rest.find("found `")? + "found `".len()..];
    let (b, _) = rest.split_once('`')?;
    Some((a, b))
}

/// Rephrase Rust-only wording. Runs after code spans were rewritten.
fn rewrite_prose(s: &str) -> String {
    let mut s = s.to_string();
    const REPLACE: &[(&str, &str)] = &[
        (", which does not implement the `Copyable` trait", ", which is not `Copyable`"),
        ("does not implement the `Copyable` trait", "is not `Copyable`"),
        ("cannot assign twice to immutable variable", "cannot assign to a `let` constant"),
        ("consider cloning the value if the performance cost is acceptable", "consider passing a copy if the performance cost is acceptable"),
        ("consider cloning the value", "consider passing a copy"),
        ("is not declared as mutable", "is declared with `let`"),
        ("cannot borrow as mutable", "cannot mutate a `let` constant"),
        ("this parameter takes ownership of the value", "this parameter consumes the value"),
        ("call this trait object", "call this function value"),
        ("trait object", "`any` value"),
        ("`self` is a `&` reference, so it cannot be written to", "`self` is immutable in a method that is not `mutating`"),
        ("is a `&` reference, so it cannot be written to", "is a `borrowing` value, so it cannot be written to"),
        ("must implement `", "must conform to `"),
        ("you must specify a type for this binding, like `Int32`", "you must specify a type for this binding, like `Int`"),
        ("unsatisfied trait bound", "unsatisfied protocol requirement"),
        ("required by a bound introduced by this call", "required by this call"),
        ("private field", "inaccessible property"),
        ("this trait has no implementations, consider adding one", "no type conforms to this protocol yet"),
        // a conformance's requirements (E0046, E0053, E0119, E0404, E0405): protocols, not traits
        ("not all trait items implemented, missing: ", "type does not conform to protocol: missing "),
        ("` from trait", "` is required by the protocol"),
        (" in implementation", " in the conformance"),
        ("has an incompatible type for trait", "does not match the protocol's requirement"),
        ("change the output type to match the trait", "change the result type to match the protocol's requirement"),
        ("change the parameter type to match the trait", "change the parameter type to match the protocol's requirement"),
        ("change the self-receiver type to match the trait", "match the protocol's requirement (`mutating` or not)"),
        ("first implementation here", "conformance declared here"),
        ("expected a type, found a trait", "expected a type, found a protocol"),
        ("expected trait, found ", "expected a protocol, found "),
        ("not a trait", "not a protocol"),
        ("must be defined only once in the value namespace of this trait", "must be declared only once in this protocol"),
        ("must be defined only once in the type namespace of this trait", "must be declared only once in this protocol"),
        ("the following trait bounds were not satisfied:", "the following protocol requirements are not met:"),
        ("but its trait bounds were not satisfied", "but its protocol requirements are not met"),
        ("a trait with a similar name exists", "a protocol with a similar name exists"),
        ("similarly named trait `", "similarly named protocol `"),
        // E0599's notes on a member that only a protocol declares
        ("the following trait defines an item ", "the following protocol declares "),
        ("the following traits define an item ", "the following protocols declare "),
        (", perhaps you need to implement it:", "; perhaps the type should conform to it:"),
        (", perhaps you need to implement one of them:", "; perhaps the type should conform to one of them:"),
        (", perhaps you need to restrict type parameter `", "; perhaps constrain generic parameter `"),
        ("consider further restricting type parameter `", "consider adding a requirement to generic parameter `"),
        ("` with unstable trait `", "` for protocol `"),
        ("` with trait `", "` for protocol `"),
        ("the type in the corresponding trait method signature", "the type in the protocol requirement's signature"),
        ("` to implement `", "` to conform to `"),
        // class references are `Rc`s (docs/book/reference/classes.md)
        ("the type `Rc` does not implement `Copyable`", "a class reference is not `Copyable`: assigning or passing it moves it"),
        ("this move could be avoided by cloning the original `Rc`, which is inexpensive", "use `copy` to share the object"),
        ("consider using `Rc.clone`", "`copy` makes a second reference to the same object"),
        ("clone the value to increment its reference count", "share the object with `copy`"),
        // a `Sendable` class and a `@Sendable` closure are `Arc`s
        ("the type `Arc` does not implement `Copyable`", "a class reference is not `Copyable`: assigning or passing it moves it"),
        ("this move could be avoided by cloning the original `Arc`, which is inexpensive", "use `copy` to share the object"),
        ("consider using `Arc.clone`", "`copy` makes a second reference to the same object"),
    ];
    for (from, to) in REPLACE {
        if s.contains(from) {
            s = s.replace(from, to);
        }
    }
    // "consider changing this parameter type in function `f` to borrow instead if owning
    // the value isn't necessary" → rustyswift's `borrowing` parameter mode.
    if let Some(rest) = s.strip_prefix("consider changing this parameter type in ") {
        let what = rest.split(" to borrow").next().unwrap_or("");
        return format!("if {what} only reads it, consider declaring this parameter `borrowing`");
    }
    // "cannot assign to a `let` constant `x`" (the error's title) → Swift's wording.
    if let Some(rest) = s.strip_prefix("cannot assign to a `let` constant `")
        && let Some(name) = rest.strip_suffix('`')
    {
        return format!("cannot assign to value: `{name}` is a `let` constant");
    }
    // "cannot borrow `xs` as mutable, as it is declared with `let`"
    if let Some(rest) = s.strip_prefix("cannot borrow `")
        && let Some(name) = rest.strip_suffix("` as mutable, as it is declared with `let`")
    {
        return format!("cannot mutate `{name}`: it is a `let` constant");
    }
    // "cannot assign to `self.n`, which is behind a `&` reference"
    if let Some(rest) = s.strip_prefix("cannot assign to `")
        && let Some(place) = rest.strip_suffix("`, which is behind a `&` reference")
    {
        return if place.starts_with("self.") || place == "self" {
            format!("cannot assign to `{place}`: `self` is immutable")
        } else {
            format!("cannot assign to `{place}`: it is a `borrowing` value")
        };
    }
    // "an implementation of `Equatable` might be missing for `P`"
    if let Some(rest) = s.strip_prefix("an implementation of `")
        && let Some((proto, rest)) = rest.split_once("` might be missing for `")
        && let Some(ty) = rest.strip_suffix('`')
    {
        return format!("`{ty}` might need to conform to `{proto}`");
    }
    // access control: "field `tag` of struct `Point` is private", "function `f` is private"
    if let Some(rest) = s.strip_prefix("field `")
        && let Some((field, rest)) = rest.split_once("` of ")
        && let Some(owner) = rest.strip_suffix(" is private")
    {
        let owner = owner.split_once(' ').map_or(owner, |(_, o)| o);
        return format!("property `{field}` of {owner} is inaccessible due to its protection level");
    }
    for kind in ["function", "method", "associated function", "struct", "unit struct", "tuple struct", "enum", "trait", "type alias", "constant", "static"] {
        if let Some(rest) = s.strip_prefix(&format!("{kind} `"))
            && let Some(name) = rest.strip_suffix("` is private")
        {
            return format!("`{name}` is inaccessible due to its protection level");
        }
        if let Some(rest) = s.strip_prefix(&format!("{kind} `"))
            && let Some(name) = rest.strip_suffix("` exists but is inaccessible")
        {
            return format!("`{name}` exists but is inaccessible due to its protection level");
        }
    }
    // serde's hint for a missing conformance: "for local types consider adding
    // `#[derive(serde.Serialize)]` to your `Secret` type"
    if let Some(rest) = s.strip_prefix("for local types consider adding `#[derive(")
        && let Some((derive, rest)) = rest.split_once(")]` to your `")
        && let Some(ty) = rest.strip_suffix("` type")
    {
        return format!("consider adding `@derive({derive})` to `{ty}`");
    }
    // "this error originates in the derive macro `Serialize` (in Nightly builds, run with
    // -Z macro-backtrace for more info)"
    if let Some(i) = s.find(" (in Nightly builds, run with -Z macro-backtrace for more info)") {
        s.truncate(i);
        s = s.replace("this error originates in the", "this error comes from the");
    }
    // "the trait bound `T: P` is not satisfied"
    if let Some(rest) = s.strip_prefix("the trait bound `")
        && let Some(bound) = rest.strip_suffix("` is not satisfied")
        // (a closure's name has `: ` in it: `{closure@main.swift:2:14: 2:35}`)
        && let Some((ty, proto)) = match bound.strip_prefix("{closure@").and_then(|r| r.split_once("}: ")) {
            Some((at, proto)) => Some((&bound[..at.len() + "{closure@".len() + 1], proto)),
            None => bound.split_once(": "),
        }
    {
        return format!("type `{ty}` does not conform to protocol `{proto}`");
    }
    // "the trait bound `T: P` is not satisfied in `W`" (an auto trait through a field)
    if let Some(rest) = s.strip_prefix("the trait bound `")
        && let Some((bound, within)) = rest.split_once("` is not satisfied in `")
        && let Some((ty, proto)) = bound.split_once(": ")
    {
        return format!("type `{ty}` does not conform to protocol `{proto}` (within `{}`)", within.trim_end_matches('`'));
    }
    // "trait bound `T: P` was not satisfied" (a note under an unmet member requirement)
    if let Some(bound) = s.strip_prefix("trait bound `").and_then(|r| r.strip_suffix("` was not satisfied")) {
        return format!("requirement `{bound}` is not met");
    }
    // "the trait `P` is not implemented for `T`" → "`T` does not conform to `P`" (also for a
    // closure, and "within `W`, …")
    let (within, rest) = match s.strip_prefix("within `").and_then(|r| r.split_once("`, ")) {
        Some((w, rest)) => (Some(w), rest),
        None => (None, s.as_str()),
    };
    if let Some(rest) = rest.strip_prefix("the trait `")
        && let Some((proto, rest)) = rest.split_once("` is not implemented for ")
        && let Some(ty) = rest.strip_prefix("closure `").or_else(|| rest.strip_prefix('`')).and_then(|t| t.strip_suffix('`'))
    {
        let what = if rest.starts_with("closure ") { "the closure" } else { "type" };
        let what = if what == "type" { format!("type `{ty}`") } else { what.to_string() };
        // (a function type is no protocol: `(Character) -> Void`)
        let does = if proto.contains("->") { format!("is not of type `{proto}`") } else { format!("does not conform to protocol `{proto}`") };
        return match within {
            Some(w) => format!("within `{w}`, {what} {does}"),
            None => format!("{what} {does}"),
        };
    }
    // "the trait `P` is implemented for `T`" (a help listing the conforming types)
    if let Some(rest) = s.strip_prefix("the trait `")
        && let Some((proto, rest)) = rest.split_once("` is implemented for `")
        && let Some(ty) = rest.strip_suffix('`')
    {
        return format!("type `{ty}` conforms to protocol `{proto}`");
    }
    // "the trait `P` is not dyn compatible" (E0038)
    if let Some(proto) = s.strip_prefix("the trait `").and_then(|r| r.strip_suffix("` is not dyn compatible")) {
        return format!("protocol `{proto}` cannot be used as a type (`any {proto}`) here");
    }
    // "the candidate is defined in the trait `P`"
    if let Some(proto) = s.strip_prefix("the candidate is defined in the trait `").and_then(|r| r.strip_suffix('`')) {
        return format!("the candidate is declared in protocol `{proto}`");
    }
    s = drop_kind_words(&s);
    s
}

/// `expected struct `[Int]`` / `found enum `Int?`` → drop the Rust kind word, then
/// realign the "expected/found" pair rustc pads to the kind words' width.
fn drop_kind_words(s: &str) -> String {
    const KINDS: &[&str] = &["struct ", "enum ", "type ", "union ", "trait "];
    let mut out = s.to_string();
    for lead in ["expected ", "found ", "for "] {
        for kind in KINDS {
            let from = format!("{lead}{kind}`");
            if out.contains(&from) {
                let to = if lead == "for " { "for type `".to_string() } else { format!("{lead}`") };
                out = out.replace(&from, &to);
            }
        }
    }
    let lines: Vec<&str> = out.split('\n').collect();
    if lines.len() == 2 {
        let (a, b) = (lines[0].trim_start(), lines[1].trim_start());
        if a.starts_with("expected `") && b.starts_with("found ") {
            return format!("expected {}\n   found {}", &a["expected ".len()..], &b["found ".len()..]);
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Code fragments
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Lifetime(String),
    /// `{integer}`, `{float}`, `{closure@…}`: kept as one token.
    Opaque(String),
    Punct(&'static str),
    Space(String),
    /// literals and anything else, passed through.
    Other(String),
}

const PUNCTS: &[&str] = &[
    "::", "->", "=>", "<", ">", "(", ")", "[", "]", "{", "}", ",", "&", ":", "+", ";", "=", ".", "*", "!", "?", "/", "|", "#", "-", "%", "^", "@", "$", "~",
];

fn tokenize(s: &str) -> Vec<Tok> {
    let b = s.as_bytes();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i..].chars().next().unwrap();
        if c.is_whitespace() {
            let start = i;
            while i < s.len() && s[i..].chars().next().unwrap().is_whitespace() {
                i += s[i..].chars().next().unwrap().len_utf8();
            }
            toks.push(Tok::Space(s[start..i].to_string()));
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < s.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            toks.push(Tok::Ident(s[start..i].to_string()));
        } else if c.is_ascii_digit() {
            let start = i;
            while i < s.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || (b[i] == b'.' && i + 1 < s.len() && b[i + 1].is_ascii_digit())) {
                i += 1;
            }
            toks.push(Tok::Other(s[start..i].to_string()));
        } else if c == '"' {
            let start = i;
            i += 1;
            while i < s.len() && b[i] != b'"' {
                if b[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(s.len());
            toks.push(Tok::Other(s[start..i].to_string()));
        } else if c == '\'' {
            // char literal `'a'` or lifetime `'a`
            let rest = &s[i + 1..];
            let mut it = rest.chars();
            if let (Some(ch), Some('\'')) = (it.next(), it.next()) {
                let len = 1 + ch.len_utf8() + 1;
                toks.push(Tok::Other(s[i..i + len].to_string()));
                i += len;
            } else {
                let start = i;
                i += 1;
                while i < s.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                toks.push(Tok::Lifetime(s[start..i].to_string()));
            }
        } else if c == '{' && let Some(len) = opaque_brace(&s[i..]) {
            toks.push(Tok::Opaque(s[i..i + len].to_string()));
            i += len;
        } else if s[i..].starts_with("&& ") || s[i..].starts_with("|| ") {
            // a logical operator in an example (`a < b && b < c`), not a reference type
            toks.push(Tok::Other(s[i..i + 2].to_string()));
            i += 2;
        } else if let Some(p) = PUNCTS.iter().find(|p| s[i..].starts_with(**p)) {
            toks.push(Tok::Punct(p));
            i += p.len();
        } else {
            toks.push(Tok::Other(c.to_string()));
            i += c.len_utf8();
        }
    }
    toks
}

/// Length of a rustc placeholder like `{integer}` or `{closure@file:1:2: 1:5}` at the start of `s`.
fn opaque_brace(s: &str) -> Option<usize> {
    for pre in ["{integer}", "{float}", "{unknown}", "{type error}"] {
        if s.starts_with(pre) {
            return Some(pre.len());
        }
    }
    let inner = s.strip_prefix('{')?;
    let word: String = inner.chars().take_while(|c| c.is_ascii_alphabetic() || *c == ' ').collect();
    if inner[word.len()..].starts_with('@') {
        let mut depth = 0;
        for (i, ch) in s.char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i + 1);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

#[derive(Clone, Debug, PartialEq)]
enum Ty {
    /// `a::b::C<args>`; `args` belong to the last segment.
    Path { segs: Vec<String>, args: Vec<Ty> },
    /// `Fn(A, B) -> R` sugar (also `fn(A) -> R` pointers).
    Func { params: Vec<Ty>, ret: Option<Box<Ty>> },
    Ref { mutable: bool, inner: Box<Ty> },
    Tuple(Vec<Ty>),
    Paren(Box<Ty>),
    Slice(Box<Ty>),
    Dyn(Vec<Ty>),
    Impl(Vec<Ty>),
    Never,
    Opaque(String),
    /// `Item = T` binding inside generic args.
    Binding(String, Box<Ty>),
    /// A lifetime argument; printed as nothing.
    Lifetime,
}

struct Parser<'a> {
    toks: &'a [Tok],
}

impl Parser<'_> {
    fn skip_ws(&self, mut i: usize) -> usize {
        while matches!(self.toks.get(i), Some(Tok::Space(_))) {
            i += 1;
        }
        i
    }
    fn punct(&self, i: usize, p: &str) -> Option<usize> {
        let i = self.skip_ws(i);
        match self.toks.get(i) {
            Some(Tok::Punct(q)) if *q == p => Some(i + 1),
            _ => None,
        }
    }
    fn ident(&self, i: usize) -> Option<(String, usize)> {
        let i = self.skip_ws(i);
        match self.toks.get(i) {
            Some(Tok::Ident(s)) => Some((s.clone(), i + 1)),
            _ => None,
        }
    }

    /// Parse one type starting at token `i`; returns the type and the next index.
    fn ty(&self, i: usize, depth: usize) -> Option<(Ty, usize)> {
        if depth > 32 {
            return None;
        }
        let i = self.skip_ws(i);
        match self.toks.get(i)? {
            Tok::Punct("&") => {
                let mut j = i + 1;
                j = self.skip_ws(j);
                if let Some(Tok::Lifetime(_)) = self.toks.get(j) {
                    j += 1;
                }
                let mut mutable = false;
                if let Some((w, k)) = self.ident(j)
                    && w == "mut"
                {
                    mutable = true;
                    j = k;
                }
                let (inner, j) = self.ty(j, depth + 1)?;
                Some((Ty::Ref { mutable, inner: Box::new(inner) }, j))
            }
            Tok::Punct("[") => {
                let (inner, mut j) = self.ty(i + 1, depth + 1)?;
                if let Some(k) = self.punct(j, ";") {
                    // `[T; N]`: skip the length
                    let mut k = k;
                    while !matches!(self.toks.get(k), Some(Tok::Punct("]")) | None) {
                        k += 1;
                    }
                    j = k;
                }
                let j = self.punct(j, "]")?;
                Some((Ty::Slice(Box::new(inner)), j))
            }
            Tok::Punct("(") => {
                let (items, trailing_comma, j) = self.list(i + 1, ")", depth)?;
                let t = match items.len() {
                    0 => Ty::Tuple(vec![]),
                    1 if !trailing_comma => Ty::Paren(Box::new(items.into_iter().next().unwrap())),
                    _ => Ty::Tuple(items),
                };
                Some((t, j))
            }
            Tok::Punct("!") => Some((Ty::Never, i + 1)),
            Tok::Opaque(s) => Some((Ty::Opaque(s.clone()), i + 1)),
            Tok::Ident(w) if w == "dyn" || w == "impl" => {
                let (bounds, j) = self.bounds(i + 1, depth)?;
                Some((if w == "dyn" { Ty::Dyn(bounds) } else { Ty::Impl(bounds) }, j))
            }
            Tok::Ident(w) if w == "fn" => {
                let j = self.punct(i + 1, "(")?;
                let (params, _, j) = self.list(j, ")", depth)?;
                let (ret, j) = self.ret(j, depth)?;
                Some((Ty::Func { params, ret }, j))
            }
            Tok::Ident(_) | Tok::Punct("::") => self.path(i, depth),
            _ => None,
        }
    }

    /// Optional `-> T`.
    fn ret(&self, j: usize, depth: usize) -> Option<(Option<Box<Ty>>, usize)> {
        match self.punct(j, "->") {
            Some(k) => {
                let (r, k) = self.ty(k, depth + 1)?;
                Some((Some(Box::new(r)), k))
            }
            None => Some((None, j)),
        }
    }

    /// Comma-separated types up to `close`. Returns (items, had trailing comma, index after close).
    fn list(&self, mut j: usize, close: &str, depth: usize) -> Option<(Vec<Ty>, bool, usize)> {
        let mut items = vec![];
        let mut trailing = false;
        loop {
            if let Some(k) = self.punct(j, close) {
                return Some((items, trailing, k));
            }
            let (t, k) = self.arg(j, depth)?;
            items.push(t);
            j = k;
            if let Some(k) = self.punct(j, ",") {
                j = k;
                trailing = true;
            } else {
                let k = self.punct(j, close)?;
                return Some((items, false, k));
            }
        }
    }

    /// A generic argument: lifetime, `Name = T` binding, or a type.
    fn arg(&self, j: usize, depth: usize) -> Option<(Ty, usize)> {
        let j = self.skip_ws(j);
        if let Some(Tok::Lifetime(_)) = self.toks.get(j) {
            return Some((Ty::Lifetime, j + 1));
        }
        if let Some((name, k)) = self.ident(j)
            && let Some(k) = self.punct(k, "=")
        {
            let (t, k) = self.ty(k, depth + 1)?;
            return Some((Ty::Binding(name, Box::new(t)), k));
        }
        self.ty(j, depth + 1)
    }

    fn bounds(&self, j: usize, depth: usize) -> Option<(Vec<Ty>, usize)> {
        let mut out = vec![];
        let mut j = j;
        loop {
            let k = self.skip_ws(j);
            let (b, k) = match self.toks.get(k) {
                Some(Tok::Lifetime(_)) => (Ty::Lifetime, k + 1),
                Some(Tok::Punct("?")) => {
                    let (_, k) = self.path(k + 1, depth)?;
                    (Ty::Lifetime, k) // `?Sized`: dropped like a lifetime
                }
                _ => self.path(k, depth)?,
            };
            out.push(b);
            match self.punct(k, "+") {
                Some(n) => j = n,
                None => return Some((out, k)),
            }
        }
    }

    fn path(&self, i: usize, depth: usize) -> Option<(Ty, usize)> {
        let mut j = self.skip_ws(i);
        let mut segs = vec![];
        if let Some(Tok::Punct("::")) = self.toks.get(j) {
            j += 1;
        }
        let mut args = vec![];
        loop {
            let (name, k) = self.ident_at(j)?;
            segs.push(name);
            j = k;
            args.clear();
            // generic args directly after the segment (no whitespace), or `::<`
            let mut gen_start = None;
            if let Some(Tok::Punct("<")) = self.toks.get(j) {
                gen_start = Some(j + 1);
            } else if let (Some(Tok::Punct("::")), Some(Tok::Punct("<"))) = (self.toks.get(j), self.toks.get(j + 1)) {
                gen_start = Some(j + 2);
            }
            if let Some(g) = gen_start
                && let Some((a, _, k)) = self.list(g, ">", depth)
            {
                args = a;
                j = k;
            }
            // Fn sugar
            let last = segs.last().map(String::as_str);
            if matches!(last, Some("Fn" | "FnMut" | "FnOnce"))
                && args.is_empty()
                && let Some(Tok::Punct("(")) = self.toks.get(j)
            {
                let (params, _, k) = self.list(j + 1, ")", depth)?;
                let (ret, k) = self.ret(k, depth)?;
                return Some((Ty::Func { params, ret }, k));
            }
            match (self.toks.get(j), self.toks.get(j + 1)) {
                (Some(Tok::Punct("::")), Some(Tok::Ident(_))) => j += 1,
                _ => break,
            }
        }
        Some((Ty::Path { segs, args }, j))
    }

    fn ident_at(&self, j: usize) -> Option<(String, usize)> {
        match self.toks.get(j) {
            Some(Tok::Ident(s)) => Some((s.clone(), j + 1)),
            _ => None,
        }
    }
}

/// If all of `s` is one Rust type (a label like `std::option::Option<i64>` with no
/// backticks), its Swift spelling.
pub fn rewrite_whole_type(s: &str) -> Option<String> {
    let toks = tokenize(s.trim());
    let p = Parser { toks: &toks };
    let (ty, j) = p.ty(0, 0)?;
    (p.skip_ws(j) == toks.len()).then(|| print_ty(&ty))
}

/// Rewrite one code fragment (the text between backticks, or a suggestion snippet).
pub fn rewrite_code(s: &str) -> String {
    if let Some(r) = rewrite_range_pattern(s) {
        return r;
    }
    // Optional's cases in a pattern (`None` not covered, #317)
    if s.trim() == "None" {
        return ".none".into();
    }

    // `*xs`: a `borrowing`/`inout` parameter or `self` read through its reference
    if let Some(rest) = s.strip_prefix('*')
        && !rest.is_empty()
        && rest.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')
    {
        return rewrite_code(rest);
    }
    let toks = tokenize(s);
    let p = Parser { toks: &toks };
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    let mut prev: Option<&Tok> = None; // previous non-space token
    let whole_never = toks.iter().filter(|t| !matches!(t, Tok::Space(_))).count() == 1;
    while i < toks.len() {
        let t = &toks[i];
        let starts_type = match t {
            Tok::Ident(_) | Tok::Opaque(_) | Tok::Punct("&") | Tok::Punct("[") | Tok::Punct("::") => {
                // `x.y`: a member name, not a type; and `a::b` was consumed as a path already
                !matches!(prev, Some(Tok::Punct(".")))
            }
            // `(`: a call when it follows a name or a closing bracket
            Tok::Punct("(") => !matches!(prev, Some(Tok::Ident(_) | Tok::Punct(")") | Tok::Punct("]") | Tok::Punct(">") | Tok::Punct("!"))),
            Tok::Punct("!") => whole_never,
            _ => false,
        };
        if starts_type
            && let Some((ty, j)) = p.ty(i, 0)
            && j > i
        {
            // `X: P`: `X` is a type, `P` the trait
            let subject = matches!(toks.get(p.skip_ws(j)), Some(Tok::Punct(":")));
            let printed = if subject { print_subject(&ty) } else { print_ty(&ty) };
            out.push_str(&printed);
            // remember the last real token consumed
            prev = toks[i..j].iter().rev().find(|t| !matches!(t, Tok::Space(_)));
            i = j;
            continue;
        }
        match t {
            Tok::Ident(w) => out.push_str(&demangle(w)),
            Tok::Lifetime(l) => out.push_str(l),
            Tok::Opaque(o) => out.push_str(o),
            Tok::Punct(q) => out.push_str(q),
            Tok::Space(w) | Tok::Other(w) => out.push_str(w),
        }
        if !matches!(t, Tok::Space(_)) {
            prev = Some(t);
        }
        i += 1;
    }
    out
}

const STRIP_ROOTS: &[&str] = &["std", "core", "alloc", "rustyswift_rt", "rustyswift_core", "crate", "prelude"];

/// A pattern rustc prints for a non-exhaustive `match` over an integer:
/// `i64::MIN..=0_i64` → `Int.min...0`, `2_i64..` → `2...`, `5_u8` → `5`.
fn rewrite_range_pattern(s: &str) -> Option<String> {
    fn bound(b: &str) -> Option<String> {
        let b = b.trim();
        if let Some((ty, c)) = b.split_once("::") {
            let c = match c {
                "MIN" => "min",
                "MAX" => "max",
                _ => return None,
            };
            return Some(format!("{}.{c}", primitive(ty)?));
        }
        let (neg, digits) = b.strip_prefix('-').map_or((false, b), |d| (true, d));
        let n = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
        if n == 0 {
            return None;
        }
        let suffix = digits[n..].trim_start_matches('_');
        if !suffix.is_empty() && primitive(suffix).is_none() {
            return None;
        }
        Some(format!("{}{}", if neg { "-" } else { "" }, &digits[..n]))
    }
    let b = s.trim();
    if let Some((lo, hi)) = b.split_once("..=") {
        return Some(format!("{}...{}", bound(lo)?, bound(hi)?));
    }
    if let Some((lo, hi)) = b.split_once("..") {
        let lo = if lo.is_empty() { String::new() } else { bound(lo)? };
        return Some(if hi.is_empty() { format!("{lo}...") } else { format!("{lo}..<{}", bound(hi)?) });
    }
    // a lone suffixed literal (`5_i64`); a plain number is left alone
    if b.contains('_') || b.ends_with(|c: char| c.is_ascii_alphabetic()) {
        return bound(b).filter(|r| r != b);
    }
    None
}

fn primitive(name: &str) -> Option<&'static str> {
    Some(match name {
        "i64" => "Int",
        "i8" => "Int8",
        "i16" => "Int16",
        "i32" => "Int32",
        "usize" => "UInt",
        "u64" => "UInt64",
        "u8" => "UInt8",
        "u16" => "UInt16",
        "u32" => "UInt32",
        "f64" => "Double",
        "f32" => "Float",
        "bool" => "Bool",
        "char" => "Character",
        _ => return None,
    })
}

/// Rust trait names with a different rustyswift protocol name.
fn protocol(name: &str) -> Option<&'static str> {
    Some(match name {
        "Copy" => "Copyable",
        "PartialEq" => "Equatable",
        // `Eq` is required only with `Hash` (`Hashable`, `lower/ty.rs`): a `Set` element or a
        // `Dictionary` key of a type that is `Equatable` but not `Hashable` (#402)
        "Eq" => "Hashable",
        "PartialOrd" | "Ord" => "Comparable",
        "Hash" => "Hashable",
        "Display" => "CustomStringConvertible",
        _ => return None,
    })
}

fn print_list(v: &[Ty]) -> String {
    v.iter().filter(|t| **t != Ty::Lifetime).map(print_ty).collect::<Vec<_>>().join(", ")
}

/// Does `T?` need `(T)?`?
fn needs_parens_for_postfix(t: &Ty) -> bool {
    match t {
        Ty::Func { .. } | Ty::Ref { .. } | Ty::Impl(_) | Ty::Dyn(_) => true,
        Ty::Path { segs, args } if segs.last().map(String::as_str).is_some_and(|s| s == "Box" || s == "Rc" || s == "Arc") => args.first().is_some_and(needs_parens_for_postfix),
        _ => false,
    }
}

fn is_marker_bound(t: &Ty) -> bool {
    match t {
        Ty::Lifetime => true,
        Ty::Path { segs, .. } => matches!(segs.last().map(String::as_str), Some("Send" | "Sync" | "SwiftSendable" | "Sized" | "Unpin")),
        _ => false,
    }
}

fn print_bounds(b: &[Ty], kw: &str) -> String {
    let real: Vec<&Ty> = b.iter().filter(|t| !is_marker_bound(t)).collect();
    match real.as_slice() {
        [] => "Any".into(),
        [f @ Ty::Func { .. }] => print_ty(f),
        _ => format!("{kw} {}", real.iter().map(|t| print_ty(t)).collect::<Vec<_>>().join(" & ")),
    }
}

fn print_ty(t: &Ty) -> String {
    match t {
        Ty::Lifetime => String::new(),
        Ty::Never => "Never".into(),
        Ty::Opaque(s) => match s.as_str() {
            "{integer}" => "Int".into(),
            "{float}" => "Double".into(),
            _ => s.clone(),
        },
        Ty::Binding(n, t) => format!("{n} == {}", print_ty(t)),
        Ty::Ref { mutable, inner } => {
            let inner = match &**inner {
                Ty::Path { segs, args } if args.is_empty() && segs.last().map(String::as_str) == Some("str") => return "String".to_string(),
                other => print_ty(other),
            };
            format!("{} {inner}", if *mutable { "inout" } else { "borrowing" })
        }
        Ty::Tuple(v) if v.is_empty() => "Void".into(),
        Ty::Tuple(v) => format!("({})", print_list(v)),
        Ty::Paren(t) => format!("({})", print_ty(t)),
        Ty::Slice(t) => format!("[{}]", print_ty(t)),
        // `dyn Animal__Class`: the class type `Animal` (a class with subclasses)
        Ty::Dyn(b) if let [Ty::Path { segs, args }] = b.iter().filter(|t| !is_marker_bound(t)).collect::<Vec<_>>().as_slice()
            && args.is_empty()
            && segs.last().is_some_and(|l| l.len() > 7 && l.ends_with("__Class")) =>
        {
            demangle(segs.last().expect("seg"))
        }
        Ty::Dyn(b) => print_bounds(b, "any"),
        Ty::Impl(b) => print_bounds(b, "some"),
        Ty::Func { params, ret } => {
            let r = match ret.as_deref() {
                None => "Void".to_string(),
                Some(r) => print_ty(r),
            };
            format!("({}) -> {r}", print_list(params))
        }
        Ty::Path { segs, args } => print_path(segs, args),
    }
}

thread_local! {
    /// How many paths `print_path` is inside (`Rc<Eq>`: `Eq` is at depth 1).
    static PATH_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Printing what a bound or an impl is about (`Eq` in `Eq: std::cmp::Eq`): a type, never a
    /// trait to rename (#402).
    static TYPE_SUBJECT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `print_ty` of the subject of a bound (`X` in `X: P`, or "implemented for `X`").
fn print_subject(t: &Ty) -> String {
    let old = TYPE_SUBJECT.with(|f| f.replace(true));
    let out = print_ty(t);
    TYPE_SUBJECT.with(|f| f.set(old));
    out
}

fn print_path(segs: &[String], args: &[Ty]) -> String {
    let depth = PATH_DEPTH.with(|d| d.replace(d.get() + 1));
    let out = print_path_at(segs, args, depth);
    PATH_DEPTH.with(|d| d.set(depth));
    out
}

fn print_path_at(segs: &[String], args: &[Ty], depth: usize) -> String {
    // `__file0_shapes::Circle`: a file's module in a multi-file module (`module.rs`)
    let mut segs: Vec<&str> = segs.iter().map(String::as_str).filter(|s| !is_file_module(s)).collect();
    if segs.is_empty() {
        return String::new();
    }
    // `std::vec::Vec`, `::rustyswift_rt::prelude::Promote` → last segment
    let library = segs.len() > 1 && STRIP_ROOTS.contains(&segs[0]);
    if library {
        segs = vec![*segs.last().unwrap()];
    }
    let args_nl: Vec<&Ty> = args.iter().filter(|a| **a != Ty::Lifetime).collect();
    if segs.len() == 1 {
        let name = segs[0];
        if args_nl.is_empty()
            && let Some(p) = primitive(name)
        {
            return p.into();
        }
        match (name, args_nl.as_slice()) {
            ("Vec" | "VecDeque", [t]) => return format!("[{}]", print_ty(t)),
            ("Option", [t]) => {
                let inner = print_ty(t);
                return if needs_parens_for_postfix(t) { format!("({inner})?") } else { format!("{inner}?") };
            }
            ("HashMap", [k, v]) => return format!("[{}: {}]", print_ty(k), print_ty(v)),
            ("HashSet", [t]) => return format!("Set<{}>", print_ty(t)),
            ("Box" | "Rc" | "Arc", [d @ Ty::Dyn(_)]) => return print_ty(d),
            // `Box<(dyn Error + 'static)>` (#317)
            ("Box" | "Rc" | "Arc", [Ty::Paren(d)]) if matches!(**d, Ty::Dyn(_)) => return print_ty(d),
            // a class type `C` is `Rc<C>` (docs/design/classes.md), a `Sendable` class `Arc<C>`
            ("Rc" | "Arc", [t]) => return print_ty(t),
            ("Field" | "Unowned", [t]) | ("Unowned", [t, _]) => return print_ty(t),
            // the runtime's wrappers of a value passed as a sequence (#359, #384)
            ("ClassSeq" | "ClassIter", [t]) => return print_ty(t),
            ("StrSeq", []) => return "String".into(),
            ("WeakRef", [t] | [t, _]) => {
                let inner = print_ty(t);
                return if needs_parens_for_postfix(t) || matches!(t, Ty::Dyn(_)) { format!("({inner})?") } else { format!("{inner}?") };
            }
            ("Vec", []) => return "Array".into(),
            ("Option", []) => return "Optional".into(),
            ("HashMap", []) => return "Dictionary".into(),
            ("HashSet", []) => return "Set".into(),
            _ => {}
        }
        // a trait: rustc writes it with its path, or bare in prose ("the `Copy` trait"). A bare
        // name inside a type is the program's own type (`Rc<Eq>` of a class `Eq`, #402).
        if args_nl.is_empty()
            && (library || (depth == 0 && !TYPE_SUBJECT.with(|t| t.get())))
            && let Some(p) = protocol(name)
        {
            return p.into();
        }
    }
    let mut out = segs.iter().map(|s| demangle(s)).collect::<Vec<_>>().join(".");
    if !args_nl.is_empty() {
        out.push('<');
        out.push_str(&args_nl.iter().map(|t| print_ty(t)).collect::<Vec<_>>().join(", "));
        out.push('>');
    }
    out
}

/// `__file3_main`: the Rust module of one file of a multi-file module.
fn is_file_module(s: &str) -> bool {
    s.strip_prefix("__file").and_then(|r| r.split_once('_')).is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Undo the lowering's name mangling and runtime prefixes:
/// `ts_count` → `count`, `ts_removeFirst_1` → `removeFirst`, `insert___at` → `insert(_:at:)`,
/// `init__x_y` → `init(x:y:)`, `__dollar0` → `$0`, `__self_x` → `self.x`.
pub fn demangle(id: &str) -> String {
    // `limit__file1`: a file-private name renamed per file (#240)
    let plain = crate::file_private::source_name(id);
    if plain.len() != id.len() {
        return demangle(plain);
    }
    // `show_ts1a2b3c4d`: an overload renamed by its signature (#301)
    let plain = crate::overloads::source_name(id);
    if plain.len() != id.len() {
        return demangle(&plain);
    }
    // `Outer__nested__Inner`: a nested type hoisted to the top level (#280)
    if id.contains("__nested__") || crate::local_types::is_local(id) {
        return crate::nested::qualified_name(id);
    }
    // a class hierarchy (`lower/hier.rs`): `Animal__Class` and `Animal__Fields` are `Animal`,
    // the body `__Animal__speak` is `Animal.speak`, the part function `__part_init__x` is `init(x:)`
    for suffix in ["__Class", "__Fields", crate::lower::EXT_SUFFIX] {
        if let Some(c) = id.strip_suffix(suffix)
            && c.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        {
            return demangle(c);
        }
    }
    // the storage of a stored property that a subclass overrides (`inherit.rs`) is the property
    if let Some(p) = id.strip_prefix(crate::inherit::STORED_PREFIX)
        && !p.is_empty()
    {
        return demangle(p);
    }
    // a subscript of a class hierarchy is a pair of methods (`inherit.rs`)
    if id.starts_with(crate::inherit::SUBSCRIPT_PREFIX) {
        return "subscript".into();
    }
    // the erased form of a closure member (`lower/dyncompat.rs`, #360)
    if let Some(m) = id.strip_prefix("__dyn_")
        && !m.is_empty()
    {
        return demangle(m);
    }
    if let Some(rest) = id.strip_prefix("__part_")
        && rest.starts_with("init")
    {
        return demangle(rest);
    }
    if let Some(rest) = id.strip_prefix("__")
        && rest.starts_with(|c: char| c.is_ascii_uppercase())
        && let Some((class, member)) = rest.split_once("__")
        && !member.is_empty()
    {
        return format!("{}.{}", demangle(class), demangle(member));
    }
    // `__op_lt_gt`, `__opp_plus_slash_minus`: a custom operator's function is the operator
    if id.starts_with("__op")
        && let Some((op, _)) = rustyswift_syntax::token::operator_of_fn_name(id)
    {
        return op;
    }
    // `__ts_s_named`: the glue of a protocol's static requirement (`lower/exist_meta.rs`);
    // `__ts_rc_init__slow`, `__ts_obj_make`, `__ts_any_m`: a `Self`-returning requirement's
    // forms (`lower/self_reqs.rs`); `__ts_set_ref_balance`: a settable property's setter
    for prefix in ["__ts_s_", "__ts_rc_", "__ts_arc_", "__ts_obj_", "__ts_any_", "__ts_set_ref_"] {
        if let Some(m) = id.strip_prefix(prefix)
            && !m.is_empty()
        {
            return demangle(m);
        }
    }
    // `__TsClone_Named`: the copy helper of a protocol's existential (`lower/self_reqs.rs`)
    if let Some(p) = id.strip_prefix("__TsClone_")
        && !p.is_empty()
    {
        return demangle(p);
    }
    // `__TsMeta_Shape`: the metatype of an existential (`any Shape.Type`)
    if let Some(p) = id.strip_prefix("__TsMeta_")
        && !p.is_empty()
    {
        return format!("{}.Type", demangle(p));
    }
    if let Some(n) = id.strip_prefix("__dollar")
        && !n.is_empty()
        && n.bytes().all(|b| b.is_ascii_digit())
    {
        return format!("${n}");
    }
    if let Some(f) = id.strip_prefix("__self_")
        && !f.is_empty()
    {
        return format!("self.{f}");
    }
    // `ts_ext__Pet__intro`: a protocol extension's shadowing member (#198) is `intro`
    if let Some(rest) = id.strip_prefix("ts_ext__")
        && let Some((_, member)) = rest.split_once("__")
        && !member.is_empty()
    {
        return demangle(member);
    }
    // `ts_rethrows_sorted__by`, `ts_rethrows_string_split__whereSeparator`: the throwing twin
    // of a `rethrows` algorithm (`stdlib/Rethrows.swift`) is the algorithm
    if let Some(rest) = id.strip_prefix("ts_rethrows_")
        && !rest.is_empty()
    {
        return demangle(rest.strip_prefix("string_").unwrap_or(rest));
    }
    if let Some(rest) = id.strip_prefix("ts_")
        && !rest.is_empty()
    {
        if matches!(rest, "at" | "at_mut" | "get" | "set" | "get_default" | "at_default") {
            return "subscript".into();
        }
        // arity suffix `_1`
        let base = match rest.rsplit_once('_') {
            Some((b, n)) if !b.is_empty() && !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) => b,
            _ => rest,
        };
        return demangle(base);
    }
    // `base__labels`: base must start with a letter (excludes `__gensym`)
    if let Some((base, labels)) = id.split_once("__")
        && base.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && !labels.is_empty()
    {
        let parts: Vec<&str> = labels.split('_').collect();
        let mut s = format!("{base}(");
        for p in parts {
            s.push_str(if p.is_empty() { "_" } else { p });
            s.push(':');
        }
        s.push(')');
        return s;
    }
    id.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn code(from: &str, to: &str) {
        assert_eq!(rewrite_code(from), to, "rewriting `{from}`");
    }

    #[test]
    fn generated_names() {
        assert_eq!(demangle("__op_lt_gt"), "<>");
        assert_eq!(demangle("__opp_plus_slash_minus"), "+/-");
        assert_eq!(demangle("__ts_s_named"), "named");
        assert_eq!(demangle("__ts_rc_init__slow"), "init(slow:)");
        assert_eq!(demangle("__ts_set_ref_balance"), "balance");
        assert_eq!(demangle("__TsMeta_Shape"), "Shape.Type");
        assert_eq!(demangle("__TsClone_Named"), "Named");
        assert_eq!(
            rewrite_message("the trait bound `Hub: __TsOp_add<Money>` is not satisfied"),
            "binary operator `+` cannot be applied to operands of type `Hub` and `Money`"
        );
        assert_eq!(
            rewrite_message("conflicting implementations of trait `__TsOp_add_assign<Money>` for type `Money`"),
            "invalid redeclaration of operator `+=` for type `Money`"
        );
        assert_eq!(
            rewrite_message("candidate #1 is defined in an impl of the trait `__Ext_String_1` for the type `String`"),
            "candidate #1 is defined in an extension of `String`"
        );
        assert!(has_generated_name("std::convert::From<&rustyswift_rt::Character>"));
        assert!(has_generated_name("which is required by `Bool: __CoreExt_Array_92<_, _>`"));
        assert!(has_generated_name("consider returning the local binding `__p6`"));
        assert!(!has_generated_name("there is a method `ts_count` with a similar name"));
        assert!(!has_generated_name("use `$0` (`__dollar0`)"));
    }

    #[test]
    fn protocol_notes() {
        assert_eq!(rewrite_message("trait bound `Box: Shape` was not satisfied"), "requirement `Box: Shape` is not met");
        assert_eq!(rewrite_message("the trait `Hashable` is implemented for `Point`"), "type `Point` conforms to protocol `Hashable`");
        assert_eq!(rewrite_message("the trait `Shape` is not dyn compatible"), "protocol `Shape` cannot be used as a type (`any Shape`) here");
        assert_eq!(rewrite_message("candidate #1 is defined in an impl of the trait `Shape` for the type `Sq`"), "candidate #1 is declared in the conformance of `Sq` to protocol `Shape`");
        assert_eq!(
            rewrite_message("the following trait defines an item `area`, perhaps you need to implement it:"),
            "the following protocol declares `area`; perhaps the type should conform to it:"
        );
    }

    #[test]
    fn conformances() {
        assert_eq!(rewrite_message("conflicting implementations of trait `Shape` for type `Circle`"), "redundant conformance of `Circle` to protocol `Shape`");
        assert_eq!(rewrite_message("cannot find trait `Shap` in this scope"), "cannot find type `Shap` in scope");
        assert_eq!(rewrite_message("method `area` has an incompatible type for trait"), "method `area` does not match the protocol's requirement");
        assert_eq!(rewrite_message("`area` from trait"), "`area` is required by the protocol");
    }

    #[test]
    fn hierarchies() {
        code("Rc<dyn Animal__Class>", "Animal");
        code("::std::rc::Rc<dyn Dog__Class>", "Dog");
        code("Vec<Rc<dyn Animal__Class>>", "[Animal]");
        code("&dyn Animal__Class", "borrowing Animal");
        code("Animal__Fields", "Animal");
        assert_eq!(demangle("__Animal__speak"), "Animal.speak");
        assert_eq!(demangle("__part_init__name"), "init(name:)");
        assert_eq!(demangle("__dyn_visit"), "visit");
        code("Visitor__Ext", "Visitor");
        assert_eq!(demangle("__stored_legs"), "legs");
        assert_eq!(demangle("__subscript_get_Grid0"), "subscript");
        assert_eq!(demangle("__Grid____subscript_set_Grid0"), "Grid.subscript");
    }

    #[test]
    fn primitives() {
        code("i64", "Int");
        code("f64", "Double");
        code("i32", "Int32");
        code("u8", "UInt8");
        code("char", "Character");
        code("bool", "Bool");
        code("()", "Void");
        code("!", "Never");
        code("{integer}", "Int");
        code("{float}", "Double");
        code("usize", "UInt");
        code("u64", "UInt64");
        code("isize", "isize");
    }

    #[test]
    fn range_patterns() {
        code("i64::MIN..=0_i64", "Int.min...0");
        code("2_i64..=i64::MAX", "2...Int.max");
        code("u8::MAX", "UInt8.max");
        code("5_i64", "5");
        code("-3_i32..", "-3...");
        code("..5_i64", "..<5");
        code("x..y", "x..y");
        code("*xs", "xs");
        code("*self.items", "self.items");
    }

    #[test]
    fn collections() {
        code("std::vec::Vec<i64>", "[Int]");
        code("Vec<i64>", "[Int]");
        code("std::string::String", "String");
        code("std::option::Option<i64>", "Int?");
        code("Option<{integer}>", "Int?");
        code("crate::fx::HashMap<std::string::String, i64>", "[String: Int]");
        code("HashSet<i64>", "Set<Int>");
        code("Vec<Vec<Option<f64>>>", "[[Double?]]");
        code("std::rc::Rc<Account>", "Account");
        code("rustyswift_rt::Field<i64>", "Int");
        code("rustyswift_rt::WeakRef<dyn Shape>", "(any Shape)?");
        code("WeakRef<Node>", "Node?");
        code("Option<Vec<i64>>", "[Int]?");
        code("[i64]", "[Int]");
        code("[u8; 4]", "[UInt8]");
        code("(i64, std::string::String)", "(Int, String)");
        code("Result<i64, Box<dyn std::error::Error>>", "Result<Int, any Error>");
    }

    #[test]
    fn functions() {
        code("Box<dyn Fn(i64) -> i64>", "(Int) -> Int");
        code("std::boxed::Box<dyn std::ops::Fn(i64) -> i64>", "(Int) -> Int");
        code("Box<dyn Fn() -> i64 + 'static>", "() -> Int");
        code("impl FnMut(i64)", "(Int) -> Void");
        code("fn(i64, bool) -> ()", "(Int, Bool) -> Void");
        code("Option<Box<dyn Fn(i64) -> i64>>", "((Int) -> Int)?");
        code("Box<dyn Shape>", "any Shape");
        code("impl Shape + Clone", "some Shape & Clone");
    }

    #[test]
    fn references_and_protocols() {
        code("&Vec<i64>", "borrowing [Int]");
        code("&mut i64", "inout Int");
        code("&'static str", "String");
        assert_eq!(
            rewrite_message("for local types consider adding `#[derive(serde::Serialize)]` to your `Secret` type"),
            "consider adding `@derive(serde.Serialize)` to `Secret`"
        );
        assert_eq!(
            rewrite_message("this error originates in the derive macro `Serialize` (in Nightly builds, run with -Z macro-backtrace for more info)"),
            "this error comes from the derive macro `Serialize`"
        );
        assert_eq!(rewrite_message("expected `&str`, found `String`"), "expected `borrowing String`, found `String`");
        assert_eq!(rewrite_message("expected `&str`, found `i64`"), "expected `String`, found `Int`");
        // a missing type is named as written, not as the core type it stands for (#427)
        assert_eq!(rewrite_message("cannot find type `HashMap` in this scope"), "cannot find type `HashMap` in this scope");
        assert_eq!(rewrite_message("cannot find macro `nosuch` in this scope"), "cannot find Rust macro `#nosuch` in this scope");
        assert_eq!(rewrite_message("use of undeclared type `HashMap`"), "use of undeclared type `HashMap`");
        // `&&` in an example is a logical operator, not two references (#427)
        assert_eq!(
            rewrite_message("use parentheses or split the comparison (`a < b && b < c`)"),
            "use parentheses or split the comparison (`a < b && b < c`)"
        );
        code("Copy", "Copyable");
        code("std::fmt::Display", "CustomStringConvertible");
        code("T: PartialEq", "T: Equatable");
    }

    #[test]
    fn runtime_paths_and_demangling() {
        code("::rustyswift_rt::Promote", "Promote");
        code("rustyswift_rt::prelude::SwiftDescription", "SwiftDescription");
        code("__file2_shapes::Circle", "Circle");
        code("crate::__file0_main::Point<i64>", "Point<Int>");
        assert_eq!(rewrite_message("field `tag` of struct `Point` is private"), "property `tag` of `Point` is inaccessible due to its protection level");
        assert_eq!(rewrite_message("function `secret` exists but is inaccessible"), "`secret` exists but is inaccessible due to its protection level");
        code("ts_count", "count");
        code("ts_rethrows_sorted__by", "sorted(by:)");
        code("ts_rethrows_string_split__whereSeparator", "split(whereSeparator:)");
        code("xs.ts_count()", "xs.count()");
        code("ts_removeFirst_1", "removeFirst");
        code("ts_ext__Pet__intro", "intro");
        code("ts_ext__Pet__greet__to", "greet(to:)");
        code("rustyswift_rt::ts_convert", "convert");
        code("insert___at", "insert(_:at:)");
        code("move__from_to", "move(from:to:)");
        code("Point::init__x_y", "Point.init(x:y:)");
        code("__dollar0", "$0");
        code("__self_count", "self.count");
        code("Describe<'_, T>", "Describe<T>");
    }

    #[test]
    fn expressions_pass_through() {
        code("xs.clone()", "xs.clone()");
        code("f(/* i64 */)", "f(/* Int */)");
        code("i < n", "i < n");
        code("a + b", "a + b");
        code("i64 + std::string::String", "Int + String");
        code("Some(5)", "Some(5)");
        code("{closure@a.swift:1:2: 1:5}", "{closure@a.swift:1:2: 1:5}");
        code("x", "x");
        code("_x", "_x");
        code("[Int]", "[Int]");
        code("(Int) -> Int", "(Int) -> Int");
        code(".purple", ".purple");
    }

    #[test]
    fn messages() {
        assert_eq!(rewrite_message("expected `String`, found `Vec<i64>`"), "expected `String`, found `[Int]`");
        assert_eq!(
            rewrite_message("expected struct `std::string::String`\n   found struct `std::vec::Vec<i64>`"),
            "expected `String`\n   found `[Int]`"
        );
        assert_eq!(rewrite_message("expected type `i64`\n found enum `std::option::Option<i64>`"), "expected `Int`\n   found `Int?`");
        assert_eq!(
            rewrite_message("move occurs because `xs` has type `std::vec::Vec<i64>`, which does not implement the `Copy` trait"),
            "move occurs because `xs` has type `[Int]`, which is not `Copyable`"
        );
        assert_eq!(rewrite_message("cannot assign twice to immutable variable `x`"), "cannot assign to value: `x` is a `let` constant");
        assert_eq!(rewrite_message("cannot find function `insert___at` in this scope"), "cannot find function `insert(_:at:)` in this scope");
        assert_eq!(rewrite_message("no method named `ts_foo` found for struct `Vec<i64>` in the current scope"), "no method named `foo` found for type `[Int]` in the current scope");
        assert_eq!(rewrite_message("the trait `std::fmt::Display` is not implemented for `P`"), "type `P` does not conform to protocol `CustomStringConvertible`");
        assert_eq!(
            rewrite_message("the trait `PartialEq<i64>` is not implemented for `Day`\n      but trait `PartialEq<Day>` is implemented for it"),
            "type `Day` does not conform to protocol `PartialEq<Int>`\nbut it conforms to protocol `PartialEq<Day>`"
        );
        assert_eq!(
            rewrite_message("consider changing this parameter type in function `sum` to borrow instead if owning the value isn't necessary"),
            "if function `sum` only reads it, consider declaring this parameter `borrowing`"
        );
        assert_eq!(rewrite_message("unbalanced ` tick"), "unbalanced ` tick");
        assert_eq!(rewrite_message("cannot borrow `xs` as mutable, as it is not declared as mutable"), "cannot mutate `xs`: it is a `let` constant");
        assert_eq!(rewrite_message("cannot assign to `self.n`, which is behind a `&` reference"), "cannot assign to `self.n`: `self` is immutable");
        assert_eq!(rewrite_message("the trait bound `Sq: Shape` is not satisfied"), "type `Sq` does not conform to protocol `Shape`");
        assert_eq!(
            rewrite_message("the trait bound `{closure@main.swift:2:14: 2:35}: Pattern` is not satisfied"),
            "type `{closure@main.swift:2:14: 2:35}` does not conform to protocol `Pattern`"
        );
        // `Eq` alone is `Hashable`'s half; a type of the program named `Eq` keeps its name (#402)
        assert_eq!(rewrite_message("the trait bound `std::rc::Rc<Pl>: std::cmp::Eq` is not satisfied"), "type `Pl` does not conform to protocol `Hashable`");
        assert_eq!(rewrite_message("the trait bound `Eq: std::cmp::Eq` is not satisfied"), "type `Eq` does not conform to protocol `Hashable`");
        assert_eq!(rewrite_message("the trait `std::cmp::Eq` is not implemented for `Eq`"), "type `Eq` does not conform to protocol `Hashable`");
        assert_eq!(rewrite_message("required for `crate::fx::HashSet<std::rc::Rc<Eq>>` to implement `std::convert::From<[std::rc::Rc<Eq>; 1]>`"), "required for `Set<Eq>` to conform to `From<[Eq]>`");
        assert_eq!(rewrite_message("an implementation of `PartialEq` might be missing for `P`"), "`P` might need to conform to `Equatable`");
    }

    #[test]
    fn whole_type_labels() {
        assert_eq!(rewrite_whole_type("std::option::Option<i64>").as_deref(), Some("Int?"));
        assert_eq!(rewrite_whole_type("{integer}").as_deref(), Some("Int"));
        assert_eq!(rewrite_whole_type("expected due to this"), None);
    }

    #[test]
    fn swift_text_is_a_fixed_point() {
        for s in ["expected `[Int]`, found `Int?`", "cannot find enum case `.purple`", "expected `)`", "`(Int) -> Int`", "`[String: Int]`"] {
            assert_eq!(rewrite_message(s), s);
        }
    }
}
