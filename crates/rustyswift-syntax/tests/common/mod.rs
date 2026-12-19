//! Compact S-expression printer for AST assertions.
#![allow(dead_code)]

use rustyswift_syntax::ast::*;
use rustyswift_syntax::Diagnostic;

pub fn parse(src: &str) -> (File, Vec<Diagnostic>) {
    rustyswift_syntax::parse_file(src)
}

/// Parse and require no diagnostics.
pub fn parse_ok(src: &str) -> File {
    let (f, d) = parse(src);
    assert!(d.is_empty(), "unexpected diagnostics for {src:?}:\n{}", fmt_diags(src, &d));
    f
}

/// Parse and return the error messages.
pub fn errors(src: &str) -> Vec<String> {
    parse(src).1.into_iter().map(|d| d.message).collect()
}

pub fn fmt_diags(src: &str, d: &[Diagnostic]) -> String {
    d.iter()
        .map(|d| format!("{} @ {:?} {:?}", d.message, d.span, src.get(d.span.lo as usize..d.span.hi as usize)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// S-expressions of the top-level items, one per line.
pub fn sexp(src: &str) -> String {
    parse_ok(src).items.iter().map(item).collect::<Vec<_>>().join("\n")
}

/// S-expression of a single expression statement source.
pub fn ex(src: &str) -> String {
    let f = parse_ok(src);
    assert_eq!(f.items.len(), 1, "expected one item in {src:?}");
    item(&f.items[0])
}

fn list<T>(xs: &[T], f: impl Fn(&T) -> String) -> String {
    xs.iter().map(f).collect::<Vec<_>>().join(" ")
}

pub fn item(i: &Item) -> String {
    let mut pre = String::new();
    for a in &i.attrs {
        pre += &format!("@{}({}) ", a.name.name, list(&a.args, |x| x.name.clone()));
    }
    if i.vis != Visibility::Default {
        pre += &format!("{:?} ", i.vis).to_lowercase();
    }
    let m = &i.mods;
    for (b, s) in [(m.is_static, "static"), (m.is_mutating, "mutating"), (m.is_consuming, "consuming"), (m.is_borrowing, "borrowing"), (m.is_indirect, "indirect"), (m.is_final, "final"), (m.is_convenience, "convenience"), (m.ownership == Some(RefOwnership::Weak), "weak"), (m.ownership == Some(RefOwnership::Unowned), "unowned")] {
        if b {
            pre += s;
            pre += " ";
        }
    }
    pre + &match &i.kind {
        ItemKind::Import(p) => format!("(import {})", list(p, |x| x.name.clone())),
        ItemKind::Func(f) => format!(
            "(func {}{} ({}){}{}{})",
            f.name.name,
            generics(&f.generics),
            list(&f.params, param),
            effects(&f.effects),
            f.ret.as_ref().map(|t| format!(" -> {}", ty(t))).unwrap_or_default(),
            f.body.as_ref().map(|b| format!(" {}", block(b))).unwrap_or_default()
        ),
        ItemKind::Init(f) => format!(
            "(init{}{} ({}){}{})",
            if f.failable { "?" } else { "" },
            generics(&f.generics),
            list(&f.params, param),
            effects(&f.effects),
            f.body.as_ref().map(|b| format!(" {}", block(b))).unwrap_or_default()
        ),
        ItemKind::Var(v) => var(v),
        ItemKind::Struct(s) => format!("(struct {}{}{} [{}])", s.name.name, generics(&s.generics), inherits(&s.inherits), list(&s.members, item)),
        ItemKind::Class(s) => format!("(class {}{}{} [{}])", s.name.name, generics(&s.generics), inherits(&s.inherits), list(&s.members, item)),
        ItemKind::Deinit(b) => format!("(deinit {})", block(b)),
        ItemKind::Enum(e) => format!(
            "(enum {}{}{} [{}] [{}])",
            e.name.name,
            generics(&e.generics),
            inherits(&e.inherits),
            list(&e.cases, case),
            list(&e.members, item)
        ),
        ItemKind::Protocol(p) => format!("(protocol {}{}{} [{}])", p.name.name, inherits(&p.inherits), wh(&p.where_clause), list(&p.members, item)),
        ItemKind::Extension(e) => format!("(extension {}{}{} [{}])", ty(&e.ty), inherits(&e.inherits), wh(&e.where_clause), list(&e.members, item)),
        ItemKind::TypeAlias(t) => format!("(typealias {}{} {})", t.name.name, generics(&t.generics), ty(&t.ty)),
        ItemKind::AssociatedType(a) => format!(
            "(associatedtype {}{}{})",
            a.name.name,
            inherits(&a.bounds),
            a.default.as_ref().map(|t| format!(" = {}", ty(t))).unwrap_or_default()
        ),
        ItemKind::Stmt(s) => stmt(s),
        ItemKind::Subscript(s) => format!(
            "(subscript ({}) -> {}{}{})",
            list(&s.params, param),
            ty(&s.ret),
            s.getter.as_ref().map(|b| format!(" get {}", block(b))).unwrap_or_default(),
            s.setter.as_ref().map(|a| accessor("set", a)).unwrap_or_default()
        ),
    }
}

fn accessor(name: &str, a: &Accessor) -> String {
    format!(" {name}{} {}", a.param.as_ref().map(|p| format!("({})", p.name)).unwrap_or_default(), block(&a.body))
}

fn var(v: &VarDecl) -> String {
    format!(
        "({} {}{}{}{})",
        if v.is_let { "let" } else { "var" },
        pat(&v.pattern),
        v.ty.as_ref().map(|t| format!(": {}", ty(t))).unwrap_or_default(),
        v.init.as_ref().map(|e| format!(" = {}", expr(e))).unwrap_or_default(),
        v.getter.as_ref().map(|b| format!(" get {}", block(b))).unwrap_or_default()
    ) + &[("set", &v.setter), ("willSet", &v.will_set), ("didSet", &v.did_set)]
        .iter()
        .filter_map(|(n, a)| a.as_ref().map(|a| accessor(n, a)))
        .collect::<String>()
}

fn case(c: &EnumCase) -> String {
    format!(
        "({}case {}{}{})",
        if c.indirect { "indirect " } else { "" },
        c.name.name,
        c.payload
            .as_ref()
            .map(|p| format!("({})", list(p, |cp| format!("{}{}", cp.label.as_ref().map(|l| format!("{}: ", l.name)).unwrap_or_default(), ty(&cp.ty)))))
            .unwrap_or_default(),
        c.raw_value.as_ref().map(|e| format!(" = {}", expr(e))).unwrap_or_default()
    )
}

fn inherits(ts: &[Type]) -> String {
    if ts.is_empty() { String::new() } else { format!(": {}", list(ts, ty)) }
}

fn generics(g: &Generics) -> String {
    let mut s = String::new();
    if !g.params.is_empty() {
        s += &format!("<{}>", list(&g.params, |p| if p.bounds.is_empty() { p.name.name.clone() } else { format!("{}: {}", p.name.name, list(&p.bounds, ty)) }));
    }
    s + &wh(&g.where_clause)
}

fn wh(r: &[Requirement]) -> String {
    if r.is_empty() {
        return String::new();
    }
    format!(
        " where {}",
        list(r, |r| match r {
            Requirement::Conforms(t, b) => format!("{}: {}", ty(t), list(b, ty)),
            Requirement::SameType(a, b) => format!("{} == {}", ty(a), ty(b)),
        })
    )
}

fn effects(e: &Effects) -> String {
    let mut s = String::new();
    if e.is_async {
        s += " async";
    }
    match &e.throws {
        Some(None) => s += " throws",
        Some(Some(t)) => s += &format!(" throws({})", ty(t)),
        None => {}
    }
    s
}

fn param(p: &Param) -> String {
    let label = p.label.as_ref().map(|l| l.name.as_str()).unwrap_or("_");
    let name = p.name.as_ref().map(|l| l.name.as_str()).unwrap_or("_");
    let mode = match p.mode {
        ParamMode::Owned => "",
        ParamMode::Borrowing => "borrowing ",
        ParamMode::Consuming => "consuming ",
        ParamMode::Inout => "inout ",
    };
    format!("[{label} {name}: {mode}{}{}]", ty(&p.ty), p.default.as_ref().map(|e| format!(" = {}", expr(e))).unwrap_or_default())
}

pub fn ty(t: &Type) -> String {
    match &t.kind {
        TypeKind::Path(segs) => segs
            .iter()
            .map(|s| if s.generic_args.is_empty() { s.name.name.clone() } else { format!("{}<{}>", s.name.name, list(&s.generic_args, ty)) })
            .collect::<Vec<_>>()
            .join("."),
        TypeKind::SelfType => "Self".into(),
        TypeKind::Array(t) => format!("[{}]", ty(t)),
        TypeKind::Dictionary(k, v) => format!("[{}: {}]", ty(k), ty(v)),
        TypeKind::Optional(t) => format!("{}?", ty(t)),
        TypeKind::Tuple(ts, _) => format!("(tuple {})", list(ts, ty)),
        TypeKind::Function { params, effects: e, ret } => format!("(fn ({}){} -> {})", list(params, ty), effects(e), ty(ret)),
        TypeKind::Some(ts) => format!("(some {})", list(ts, ty)),
        TypeKind::Any(ts) => format!("(any {})", list(ts, ty)),
        TypeKind::Composition(ts) => format!("(& {})", list(ts, ty)),
        TypeKind::Suppressed(t) => format!("~{}", ty(t)),
        TypeKind::Infer => "_".into(),
    }
}

pub fn block(b: &Block) -> String {
    format!("{{{}}}", list(&b.stmts, stmt))
}

fn opt_label(l: &Option<Ident>) -> String {
    l.as_ref().map(|l| format!("{}: ", l.name)).unwrap_or_default()
}

pub fn stmt(s: &Stmt) -> String {
    match &s.kind {
        StmtKind::Item(i) => item(i),
        StmtKind::Expr(e) => expr(e),
        StmtKind::Return(e) => match e {
            Some(e) => format!("(return {})", expr(e)),
            None => "(return)".into(),
        },
        StmtKind::Throw(e) => format!("(throw {})", expr(e)),
        StmtKind::Break(l) => format!("(break{})", l.as_ref().map(|l| format!(" {}", l.name)).unwrap_or_default()),
        StmtKind::Continue(l) => format!("(continue{})", l.as_ref().map(|l| format!(" {}", l.name)).unwrap_or_default()),
        StmtKind::Guard { conds, else_block } => format!("(guard {} else {})", list(conds, cond), block(else_block)),
        StmtKind::While { label, conds, body } => format!("({}while {} {})", opt_label(label), list(conds, cond), block(body)),
        StmtKind::Repeat { label, body, cond } => format!("({}repeat {} while {})", opt_label(label), block(body), expr(cond)),
        StmtKind::For { label, is_case, pattern, seq, where_clause, body, .. } => format!(
            "({}for {}{} in {}{} {})",
            opt_label(label),
            if *is_case { "case " } else { "" },
            pat(pattern),
            expr(seq),
            where_clause.as_ref().map(|w| format!(" where {}", expr(w))).unwrap_or_default(),
            block(body)
        ),
        StmtKind::Do { body, catches } => format!(
            "(do {}{})",
            block(body),
            catches
                .iter()
                .map(|c| format!(
                    " (catch{}{} {})",
                    if c.patterns.is_empty() { String::new() } else { format!(" {}", list(&c.patterns, pat)) },
                    c.where_clause.as_ref().map(|w| format!(" where {}", expr(w))).unwrap_or_default(),
                    block(&c.body)
                ))
                .collect::<String>()
        ),
        StmtKind::Defer(b) => format!("(defer {})", block(b)),
        StmtKind::Fallthrough => "(fallthrough)".into(),
        StmtKind::Labeled(l, s) => format!("({}: {})", l.name, stmt(s)),
    }
}

fn cond(c: &Condition) -> String {
    match c {
        Condition::Expr(e) => expr(e),
        Condition::OptionalBinding { is_let, pattern, ty: t, init, .. } => format!(
            "({} {}{}{})",
            if *is_let { "let" } else { "var" },
            pat(pattern),
            t.as_ref().map(|t| format!(": {}", ty(t))).unwrap_or_default(),
            init.as_ref().map(|e| format!(" = {}", expr(e))).unwrap_or_default()
        ),
        Condition::Case { pattern, init, .. } => format!("(case {} = {})", pat(pattern), expr(init)),
    }
}

fn arg(a: &Arg) -> String {
    match &a.label {
        Some(l) => format!("{}: {}", l.name, expr(&a.value)),
        None => expr(&a.value),
    }
}

pub fn binop(op: BinOp) -> &'static str {
    use BinOp::*;
    match op {
        Add => "+",
        Sub => "-",
        Mul => "*",
        Div => "/",
        Rem => "%",
        BitAnd => "&",
        BitOr => "|",
        BitXor => "^",
        Shl => "<<",
        Shr => ">>",
        Eq => "==",
        Ne => "!=",
        Identical => "===",
        NotIdentical => "!==",
        PatternMatch => "~=",
        Lt => "<",
        Le => "<=",
        Gt => ">",
        Ge => ">=",
        And => "&&",
        Or => "||",
        NilCoalesce => "??",
        RangeHalfOpen => "..<",
        RangeClosed => "...",
        WrapAdd => "&+",
        WrapSub => "&-",
        WrapMul => "&*",
        MaskShl => "&<<",
        MaskShr => "&>>",
    }
}

pub fn expr(e: &Expr) -> String {
    match &e.kind {
        ExprKind::OperatorRef(op) => format!("(op {})", binop(*op)),
        ExprKind::Specialize(b, g) => format!("{}<{}>", expr(b), g.iter().map(ty).collect::<Vec<_>>().join(" ")),
        ExprKind::Int(s) | ExprKind::Float(s) => s.clone(),
        ExprKind::Str(parts) => format!(
            "\"{}\"",
            parts
                .iter()
                .map(|p| match p {
                    StrPart::Lit(s) => s.escape_debug().to_string(),
                    StrPart::Interp(e) => format!("\\({})", expr(e)),
                })
                .collect::<String>()
        ),
        ExprKind::Char(c) => format!("{c:?}"),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Nil => "nil".into(),
        ExprKind::Ident(id, g) => {
            if g.is_empty() {
                id.name.clone()
            } else {
                format!("{}<{}>", id.name, list(g, ty))
            }
        }
        ExprKind::SelfValue => "self".into(),
        ExprKind::Super => "super".into(),
        ExprKind::SelfType => "Self".into(),
        ExprKind::Dollar(n, _) => format!("${n}"),
        ExprKind::Discard => "_".into(),
        ExprKind::ImplicitMember(id) => format!(".{}", id.name),
        ExprKind::Member(b, id) => format!("(. {} {})", expr(b), id.name),
        ExprKind::Call(c, args) => format!("(call {}{}{})", expr(c), if args.is_empty() { "" } else { " " }, list(args, arg)),
        ExprKind::Subscript(c, args) => format!("(sub {} {})", expr(c), list(args, arg)),
        ExprKind::ForceUnwrap(x) => format!("(! {})", expr(x)),
        ExprKind::OptionalChain(x) => format!("(?chain {})", expr(x)),
        ExprKind::Unary(op, x) => format!("({} {})", match op { UnOp::Neg => "neg", UnOp::Not => "not", UnOp::BitNot => "bitnot", UnOp::Plus => "pos" }, expr(x)),
        ExprKind::Binary(op, a, b) => format!("({} {} {})", binop(*op), expr(a), expr(b)),
        ExprKind::Assign(op, a, b) => format!("({}= {} {})", if *op == AssignOp::Assign { String::new() } else { format!("{op:?}") }, expr(a), expr(b)),
        ExprKind::Ternary(c, a, b) => format!("(? {} {} {})", expr(c), expr(a), expr(b)),
        ExprKind::Cast(x, k, t) => format!("({} {} {})", match k { CastKind::As => "as", CastKind::AsOptional => "as?", CastKind::AsForce => "as!", CastKind::Is => "is" }, expr(x), ty(t)),
        ExprKind::InOut(x) => format!("(& {})", expr(x)),
        ExprKind::Try(k, x) => format!("({} {})", match k { TryKind::Plain => "try", TryKind::Optional => "try?", TryKind::Force => "try!" }, expr(x)),
        ExprKind::Await(x) => format!("(await {})", expr(x)),
        ExprKind::Ownership(op, x) => format!("({} {})", format!("{op:?}").to_lowercase(), expr(x)),
        ExprKind::Tuple(args) => format!("(tuple {})", list(args, arg)),
        ExprKind::Paren(x) => format!("(paren {})", expr(x)),
        ExprKind::Array(xs) => format!("[{}]", list(xs, expr)),
        ExprKind::Dictionary(kv) => {
            if kv.is_empty() {
                "[:]".into()
            } else {
                format!("[{}]", list(kv, |(k, v)| format!("{}: {}", expr(k), expr(v))))
            }
        }
        ExprKind::Closure(c) => {
            let mut s = String::from("(closure");
            if !c.captures.is_empty() {
                s += &format!(" [{}]", list(&c.captures, |x| x.name.name.clone()));
            }
            if let Some(ps) = &c.params {
                s += &format!(
                    " ({})",
                    list(ps, |p| format!(
                        "{}{}",
                        p.name.as_ref().map(|n| n.name.as_str()).unwrap_or("_"),
                        p.ty.as_ref().map(|t| format!(": {}{}", if p.mode == ParamMode::Inout { "inout " } else { "" }, ty(t))).unwrap_or_default()
                    ))
                );
            }
            s += &effects(&c.effects);
            if let Some(r) = &c.ret {
                s += &format!(" -> {}", ty(r));
            }
            s + &format!(" {})", block(&c.body))
        }
        ExprKind::If(i) => if_expr(i),
        ExprKind::Switch(sw) => format!(
            "(switch {} {})",
            expr(&sw.subject),
            list(&sw.cases, |c| {
                let head = if c.items.is_empty() {
                    "default".to_string()
                } else {
                    format!(
                        "case {}",
                        c.items
                            .iter()
                            .map(|ci| format!("{}{}", pat(&ci.pattern), ci.where_clause.as_ref().map(|w| format!(" where {}", expr(w))).unwrap_or_default()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                format!("[{head}: {}]", list(&c.body, stmt))
            })
        ),
        ExprKind::Range(lo, hi, closed) => format!(
            "(range{} {} {})",
            if *closed { "..." } else { "..<" },
            lo.as_ref().map(|e| expr(e)).unwrap_or("_".into()),
            hi.as_ref().map(|e| expr(e)).unwrap_or("_".into())
        ),
        ExprKind::Macro(m) => {
            let path = m.path.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(".");
            match &m.function {
                Some(f) => format!("#{path}[{f}]"),
                None => format!("#{path}"),
            }
        }
        ExprKind::CasePattern(p) => format!("(case {})", pat(p)),
        ExprKind::Error => "<error>".into(),
    }
}

fn if_expr(i: &IfExpr) -> String {
    format!(
        "(if {} {}{})",
        list(&i.conds, cond),
        block(&i.then_block),
        match &i.else_branch {
            None => String::new(),
            Some(ElseBranch::Block(b)) => format!(" else {}", block(b)),
            Some(ElseBranch::If(e)) => format!(" else {}", expr(e)),
        }
    )
}

pub fn pat(p: &Pattern) -> String {
    match &p.kind {
        PatternKind::Wildcard => "_".into(),
        PatternKind::Ident(i) => i.name.clone(),
        PatternKind::Binding { is_let, inner } => format!("({} {})", if *is_let { "let" } else { "var" }, pat(inner)),
        PatternKind::Tuple(ps) => format!("(tuple {})", list(ps, pat)),
        PatternKind::EnumCase { ty: t, case, payload } => format!(
            "({}.{}{})",
            t.as_ref().map(|segs| segs.iter().map(|s| s.name.name.clone()).collect::<Vec<_>>().join(".")).unwrap_or_default(),
            case.name,
            payload
                .as_ref()
                .map(|args| format!(
                    " {}",
                    list(args, |a| format!("{}{}", a.label.as_ref().map(|l| format!("{}: ", l.name)).unwrap_or_default(), pat(&a.pattern)))
                ))
                .unwrap_or_default()
        ),
        PatternKind::Literal(e) => format!("(lit {})", expr(e)),
        PatternKind::Range { lo, hi, closed } => format!(
            "(range{} {} {})",
            if *closed { "..." } else { "..<" },
            lo.as_ref().map(expr).unwrap_or("_".into()),
            hi.as_ref().map(expr).unwrap_or("_".into())
        ),
        PatternKind::OptionalSome(p) => format!("{}?", pat(p)),
        PatternKind::Typed(p, t) => format!("({}: {})", pat(p), ty(t)),
        PatternKind::Is(t) => format!("(is {})", ty(t)),
        PatternKind::Cast(p, t) => format!("({} as {})", pat(p), ty(t)),
    }
}
