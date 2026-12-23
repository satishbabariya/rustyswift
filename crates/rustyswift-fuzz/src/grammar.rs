//! Grammar-aware generation of rustyswift programs, plus random building blocks used by the
//! mutator (token vocabulary, deep nesting, pathological repetitions).
//!
//! The generator aims at programs the parser accepts (so the lowering gets exercised) but
//! deliberately mixes in odd-but-legal shapes: unicode identifiers, huge literals, labels,
//! `inout`, `throws`, generics, nested closures, string interpolation inside interpolation.

use crate::rng::Rng;

pub const KEYWORDS: &[&str] = &[
    "as", "break", "case", "catch", "class", "continue", "default", "defer", "deinit", "do", "else", "enum",
    "extension", "fallthrough", "false", "fileprivate", "for", "func", "guard", "if", "import", "in", "init",
    "inout", "internal", "is", "let", "nil", "operator", "private", "protocol", "public", "repeat", "rethrows",
    "return", "self", "Self", "static", "struct", "subscript", "super", "switch", "throw", "throws", "true",
    "try", "typealias", "var", "where", "while", "associatedtype", "mutating", "consuming", "borrowing",
    "copy", "consume", "borrow", "some", "any", "get", "set", "willSet", "didSet", "lazy", "weak", "unowned",
    "indirect", "async", "await", "_",
];

pub const PUNCT: &[&str] = &[
    "(", ")", "[", "]", "{", "}", ",", ";", ":", "@", "#", ".", "->", "=", "==", "!=", "+", "-", "*", "/", "%",
    "&", "|", "^", "~", "!", "?", "??", "<", ">", "<=", ">=", "<<", ">>", "&&", "||", "...", "..<", "+=", "-=",
    "*=", "/=", "&+", "&-", "&*", "?.", "!.", "===", "\\", "$", "$0", "$1", "`", "'", "\"", "\"\"\"", "#\"",
    "\"#", "\\(", "/*", "*/", "//", "\n", "\t", "\r\n", " ", "\u{0}", "\u{feff}", "\u{200d}", "é", "🇨🇭",
    "👨\u{200d}👩\u{200d}👧", "\u{301}", "λ", "日本", "ß", "\u{2028}",
];

pub const TYPES: &[&str] = &[
    "Int", "Int8", "Int16", "Int32", "Int64", "UInt", "UInt8", "UInt64", "Double", "Float", "Bool", "String",
    "Character", "Void", "Never", "[Int]", "[String: Int]", "Int?", "Set<Int>", "(Int, String)", "(Int) -> Int",
    "() -> Void", "[[Double]]", "String?", "T", "Self", "any P", "some P", "S", "E", "Box<Int>", "Result<Int, E>",
];

const IDENTS: &[&str] = &[
    "x", "y", "z", "a", "b", "n", "i", "s", "xs", "ys", "value", "count", "first", "isEmpty", "map", "filter",
    "reduce", "append", "f", "g", "h", "run", "make", "total", "acc", "name", "id", "data", "result", "error",
    "élan", "λ", "日本", "_x", "x1", "Self", "self", "move", "type", "fn", "impl", "mut", "ref", "loop", "match",
    "crate", "super", "unsafe", "dyn", "box", "async", "where", "trait", "mod", "pub", "use", "extern", "const",
    "static", "r#x", "__self_n", "ts_count", "init__x", "main", "print", "Some", "None", "Ok", "Err", "Vec",
    "String", "Option",
];

const TYPE_NAMES: &[&str] = &["S", "P", "E", "Box", "Point", "Shape", "Node", "Stack", "Err", "Vec", "Option", "Ünï", "T"];

const LABELS: &[&str] = &["_", "x", "from", "to", "at", "with", "of", "by", "in", "label"];

pub struct Gen<'r> {
    pub r: &'r mut Rng,
    depth: u32,
    max_depth: u32,
}

impl<'r> Gen<'r> {
    pub fn new(r: &'r mut Rng, max_depth: u32) -> Self {
        Gen { r, depth: 0, max_depth }
    }

    fn deep(&self) -> bool {
        self.depth >= self.max_depth
    }

    pub fn ident(&mut self) -> String {
        if self.r.chance(1, 40) {
            // a fresh random identifier, sometimes unicode or escaped
            let mut s = String::new();
            let n = self.r.range(1, 12);
            for i in 0..n {
                let c = match self.r.below(10) {
                    0 => 'é',
                    1 => 'λ',
                    2 if i > 0 => (b'0' + self.r.below(10) as u8) as char,
                    3 => '_',
                    _ => (b'a' + self.r.below(26) as u8) as char,
                };
                s.push(c);
            }
            if self.r.chance(1, 5) {
                return format!("`{s}`");
            }
            return s;
        }
        self.r.pick(IDENTS).to_string()
    }

    fn small_ident(&mut self) -> String {
        self.r.pick(&["x", "y", "z", "a", "b", "n", "i", "s", "xs", "v"]).to_string()
    }

    pub fn type_name(&mut self) -> String {
        self.r.pick(TYPE_NAMES).to_string()
    }

    pub fn ty(&mut self) -> String {
        self.depth += 1;
        let t = if self.deep() || self.r.chance(2, 3) {
            self.r.pick(TYPES).to_string()
        } else {
            match self.r.below(9) {
                0 => format!("[{}]", self.ty()),
                1 => format!("[{}: {}]", self.ty(), self.ty()),
                2 => format!("{}?", self.ty()),
                3 => format!("({}, {})", self.ty(), self.ty()),
                4 => format!("({}) -> {}", self.ty(), self.ty()),
                5 => format!("({}) throws -> {}", self.ty(), self.ty()),
                6 => format!("{}<{}>", self.type_name(), self.ty()),
                7 => format!("inout {}", self.ty()),
                _ => format!("{}.{}", self.type_name(), self.type_name()),
            }
        };
        self.depth -= 1;
        t
    }

    pub fn int_lit(&mut self) -> String {
        match self.r.below(14) {
            0 => "0".into(),
            1 => "9223372036854775807".into(),
            2 => "9223372036854775808".into(),
            3 => "-9223372036854775808".into(),
            4 => "340282366920938463463374607431768211456".into(),
            5 => "0xFFFF_FFFF_FFFF_FFFF_FFFF".into(),
            6 => "0b1010_1010".into(),
            7 => "0o777".into(),
            8 => "1_000_000".into(),
            9 => "99999999999999999999999999999999999999999999999999".into(),
            10 => "0x".into(),
            11 => "1e400".into(),
            12 => "1.5e-400".into(),
            _ => self.r.below(1000).to_string(),
        }
    }

    pub fn string_lit(&mut self) -> String {
        self.depth += 1;
        let s = match self.r.below(8) {
            0 if !self.deep() => format!("\"a \\({}) b\"", self.expr()),
            1 => "\"\\u{1F600} \\n\\t\\\\ \\\"q\\\" \\0\"".into(),
            2 => "#\"raw \\(not) \"quoted\" \"#".into(),
            3 if !self.deep() => format!("\"\"\"\n    line \\({})\n    end\n    \"\"\"", self.expr()),
            4 => "\"🇨🇭e\\u{301}👨\u{200d}👩\u{200d}👧\"".into(),
            5 => "\"\\u{D800}\"".into(),
            6 => "\"\"".into(),
            _ => format!("\"{}\"", self.ident()),
        };
        self.depth -= 1;
        s
    }

    fn args(&mut self, n: usize) -> String {
        let mut v = Vec::new();
        for _ in 0..n {
            let e = self.expr();
            if self.r.chance(1, 3) {
                let l = self.r.pick(LABELS);
                if *l == "_" {
                    v.push(e);
                } else {
                    v.push(format!("{l}: {e}"));
                }
            } else if self.r.chance(1, 8) {
                v.push(format!("&{}", self.small_ident()));
            } else {
                v.push(e);
            }
        }
        v.join(", ")
    }

    pub fn closure(&mut self) -> String {
        self.depth += 1;
        let body = if self.r.chance(1, 2) { self.expr() } else { let n = self.r.range(1, 3); self.stmts(n) };
        let c = match self.r.below(5) {
            0 => format!("{{ {body} }}"),
            1 => format!("{{ {} in {body} }}", self.small_ident()),
            2 => format!("{{ ({}: {}, {}) -> {} in {body} }}", self.small_ident(), self.ty(), self.small_ident(), self.ty()),
            3 => "{ $0 + $1 }".to_string(),
            _ => format!("{{ [{}] {} in {body} }}", self.small_ident(), self.small_ident()),
        };
        self.depth -= 1;
        c
    }

    pub fn expr(&mut self) -> String {
        self.depth += 1;
        let e = if self.deep() {
            match self.r.below(4) {
                0 => self.int_lit(),
                1 => self.small_ident(),
                2 => "nil".into(),
                _ => "\"s\"".into(),
            }
        } else {
            match self.r.below(36) {
                0..=3 => self.int_lit(),
                4..=7 => self.small_ident(),
                8 => self.string_lit(),
                9 => format!("{} {} {}", self.expr(), self.r.pick(&["+", "-", "*", "/", "%", "==", "!=", "<", "<=", "&&", "||", "??", "..<", "...", "<<", "&", "|", "^", "&+"]), self.expr()),
                10 => format!("{}{}", self.r.pick(&["-", "!", "~", "+"]), self.expr()),
                11 => format!("{}({})", self.ident(), { let n = self.r.below(4) as usize; self.args(n) }),
                12 => format!("{}.{}", self.expr(), self.ident()),
                13 => format!("{}.{}({})", self.small_ident(), self.ident(), { let n = self.r.below(3) as usize; self.args(n) }),
                14 => format!("{}[{}]", self.small_ident(), self.expr()),
                15 => format!("[{}]", { let n = self.r.below(4) as usize; self.args(n) }),
                16 => format!("[{}: {}, {}: {}]", self.expr(), self.expr(), self.expr(), self.expr()),
                17 => format!("({}, {})", self.expr(), self.expr()),
                18 => format!("({})", self.expr()),
                19 => self.closure(),
                20 => format!("{}({}) {}", self.ident(), self.expr(), self.closure()),
                21 => format!("{} ? {} : {}", self.expr(), self.expr(), self.expr()),
                22 => format!("try {}", self.expr()),
                23 => format!("try? {}", self.expr()),
                24 => format!("try! {}", self.expr()),
                25 => format!("{} as {}", self.expr(), self.ty()),
                26 => format!("{} as? {}", self.expr(), self.ty()),
                27 => format!("{} is {}", self.expr(), self.ty()),
                28 => format!(".{}", self.ident()),
                29 => format!(".{}({})", self.ident(), self.expr()),
                30 => format!("{}!", self.small_ident()),
                31 => format!("{}({})", self.type_name(), { let n = self.r.below(3) as usize; self.args(n) }),
                32 => format!("{}<{}>({})", self.type_name(), self.ty(), self.expr()),
                33 => format!("{} {}", self.r.pick(&["copy", "consume", "borrow"]), self.small_ident()),
                34 => format!("if {} {{ {} }} else {{ {} }}", self.expr(), self.expr(), self.expr()),
                _ => format!("switch {} {{ case {}: {} default: {} }}", self.expr(), self.pattern(), self.expr(), self.expr()),
            }
        };
        self.depth -= 1;
        e
    }

    pub fn pattern(&mut self) -> String {
        self.depth += 1;
        let p = if self.deep() {
            "_".into()
        } else {
            match self.r.below(10) {
                0 => "_".into(),
                1 => self.int_lit(),
                2 => format!("let {}", self.small_ident()),
                3 => format!(".{}", self.ident()),
                4 => format!(".{}(let {})", self.ident(), self.small_ident()),
                5 => format!("({}, {})", self.pattern(), self.pattern()),
                6 => format!("{}...{}", self.r.below(10), self.r.below(100)),
                7 => format!("{}.{}(var {}, _)", self.type_name(), self.ident(), self.small_ident()),
                8 => "\"str\"".into(),
                _ => format!("let {}?", self.small_ident()),
            }
        };
        self.depth -= 1;
        p
    }

    pub fn stmt(&mut self) -> String {
        self.depth += 1;
        let s = if self.deep() {
            format!("print({})", self.small_ident())
        } else {
            match self.r.below(24) {
                0..=2 => format!("let {} = {}", self.small_ident(), self.expr()),
                3 => format!("var {}: {} = {}", self.small_ident(), self.ty(), self.expr()),
                4 => format!("{} = {}", self.small_ident(), self.expr()),
                5 => format!("{} += {}", self.small_ident(), self.expr()),
                6 => { let n = self.r.below(3) as usize; format!("print({})", self.args(n)) }
                7 => format!("if {} {{\n{}\n}} else if {} {{\n{}\n}}", self.expr(), self.stmts(2), self.expr(), self.stmts(1)),
                8 => format!("if let {} = {} {{\n{}\n}}", self.small_ident(), self.expr(), self.stmts(2)),
                9 => format!("guard let {} = {} else {{ return }}", self.small_ident(), self.expr()),
                10 => format!("guard {} else {{ {} }}", self.expr(), self.r.pick(&["return", "break", "continue", "throw E.bad", "fatalError()"])),
                11 => format!("while {} {{\n{}\n}}", self.expr(), self.stmts(2)),
                12 => format!("for {} in {} {{\n{}\n}}", self.pattern(), self.expr(), self.stmts(2)),
                13 => format!("for {} in {} where {} {{ {} }}", self.small_ident(), self.expr(), self.expr(), self.stmt()),
                14 => format!("repeat {{\n{}\n}} while {}", self.stmts(2), self.expr()),
                15 => {
                    let mut s = format!("switch {} {{\n", self.expr());
                    for _ in 0..self.r.range(1, 4) {
                        s += &format!("case {}{}: {}\n", self.pattern(), if self.r.chance(1, 4) { format!(" where {}", self.expr()) } else { String::new() }, self.stmts(1));
                    }
                    if self.r.chance(1, 2) {
                        s += "default: break\n";
                    }
                    s + "}"
                }
                16 => format!("do {{\n{}\n}} catch {} {{\n{}\n}} catch {{ print(error) }}", self.stmts(2), self.pattern(), self.stmts(1)),
                17 => format!("return {}", self.expr()),
                18 => format!("throw {}", self.expr()),
                19 => self.r.pick(&["break", "continue", "return", "fallthrough", "defer { print(1) }"]).to_string(),
                20 => format!("{}: while true {{ break {} }}", self.small_ident(), self.small_ident()),
                21 => format!("_ = {}", self.expr()),
                22 => self.decl(),
                _ => self.expr(),
            }
        };
        self.depth -= 1;
        s
    }

    pub fn stmts(&mut self, n: u64) -> String {
        let mut v = Vec::new();
        for _ in 0..n {
            v.push(self.stmt());
        }
        v.join("\n")
    }

    fn params(&mut self) -> String {
        let mut v = Vec::new();
        for _ in 0..self.r.below(4) {
            let conv = self.r.pick(&["", "", "", "inout ", "borrowing ", "consuming "]);
            let label = self.r.pick(LABELS);
            let name = self.small_ident();
            let def = if self.r.chance(1, 6) { format!(" = {}", self.expr()) } else { String::new() };
            v.push(format!("{label} {name}: {conv}{}{def}", self.ty()));
        }
        v.join(", ")
    }

    fn generics(&mut self) -> String {
        match self.r.below(5) {
            0 => "<T>".to_string(),
            1 => format!("<T: {}>", self.r.pick(&["P", "Equatable", "Comparable", "Hashable", "CustomStringConvertible", "Copyable"])),
            2 => "<T, U>".to_string(),
            _ => String::new(),
        }
    }

    pub fn func(&mut self) -> String {
        let mods = self.r.pick(&["", "", "static ", "mutating ", "consuming ", "private ", "public "]);
        let g = self.generics();
        let th = self.r.pick(&["", "", " throws", " throws(E)", " rethrows"]);
        let ret = if self.r.chance(1, 2) { format!(" -> {}", self.ty()) } else { String::new() };
        let wh = if self.r.chance(1, 8) { " where T: Equatable".to_string() } else { String::new() };
        let name = self.ident();
        let params = self.params();
        self.depth += 1;
        let n = self.r.range(1, 4);
        let body = self.stmts(n);
        self.depth -= 1;
        format!("{mods}func {name}{g}({params}){th}{ret}{wh} {{\n{body}\n}}")
    }

    pub fn decl(&mut self) -> String {
        self.depth += 1;
        let d = if self.deep() {
            format!("let {} = 1", self.small_ident())
        } else {
            match self.r.below(12) {
                0..=2 => self.func(),
                3 => {
                    let name = self.type_name();
                    let g = self.generics();
                    let conf = if self.r.chance(1, 2) { format!(": {}", self.r.pick(&["P", "Equatable", "Hashable", "CustomStringConvertible", "Error", "Copyable"])) } else { String::new() };
                    let mut body = String::new();
                    for _ in 0..self.r.range(0, 4) {
                        body += &format!("    {} {}: {}\n", self.r.pick(&["let", "var"]), self.small_ident(), self.ty());
                    }
                    if self.r.chance(1, 2) {
                        body += &format!("    init({}) {{ {} }}\n", self.params(), self.stmt());
                    }
                    for _ in 0..self.r.below(3) {
                        body += &self.func();
                        body += "\n";
                    }
                    if self.r.chance(1, 4) {
                        body += &format!("    var {}: {} {{ {} }}\n", self.small_ident(), self.ty(), self.expr());
                    }
                    format!("struct {name}{g}{conf} {{\n{body}}}")
                }
                4 => {
                    let name = self.type_name();
                    let mut body = String::new();
                    for _ in 0..self.r.range(1, 4) {
                        body += &match self.r.below(4) {
                            0 => format!("    case {}\n", self.ident()),
                            1 => format!("    case {}({})\n", self.ident(), self.ty()),
                            2 => format!("    case {}({}: {}, {}: {})\n", self.ident(), self.small_ident(), self.ty(), self.small_ident(), self.ty()),
                            _ => format!("    case {}, {}\n", self.ident(), self.ident()),
                        };
                    }
                    if self.r.chance(1, 3) {
                        body += &self.func();
                    }
                    let ind = if self.r.chance(1, 6) { "indirect " } else { "" };
                    let conf = if self.r.chance(1, 2) { format!(": {}", self.r.pick(&["Error", "Equatable", "Int", "String", "P"])) } else { String::new() };
                    format!("{ind}enum {name}{}{conf} {{\n{body}\n}}", self.generics())
                }
                5 => {
                    let mut body = String::new();
                    for _ in 0..self.r.range(0, 3) {
                        body += &match self.r.below(3) {
                            0 => format!("    func {}({}) -> {}\n", self.ident(), self.params(), self.ty()),
                            1 => format!("    var {}: {} {{ get }}\n", self.small_ident(), self.ty()),
                            _ => "    associatedtype Item\n".to_string(),
                        };
                    }
                    format!("protocol {} {{\n{body}}}", self.type_name())
                }
                6 => format!("extension {}{} {{\n{}\n}}", self.r.pick(&["S", "P", "Int", "String", "[Int]", "Array", "E"]), if self.r.chance(1, 2) { ": P" } else { "" }, self.func()),
                7 => format!("typealias {} = {}", self.type_name(), self.ty()),
                8 => format!("@derive(Clone, Copy) struct {} {{ var {}: {} }}", self.type_name(), self.small_ident(), self.ty()),
                9 => format!("import {}", self.r.pick(&["Foundation", "std", "rustyswift_rt", "Swift"])),
                10 => format!("let {}: {} = {}", self.small_ident(), self.ty(), self.expr()),
                _ => format!("var {} = {}", self.small_ident(), self.expr()),
            }
        };
        self.depth -= 1;
        d
    }

    /// A whole program: declarations and top-level statements.
    pub fn program(&mut self) -> String {
        let mut out = String::new();
        let n = self.r.range(1, 10);
        for _ in 0..n {
            if self.r.chance(1, 2) {
                out += &self.decl();
            } else {
                out += &self.stmt();
            }
            out.push('\n');
        }
        out
    }

    /// One random token from the vocabulary.
    pub fn token(&mut self) -> String {
        match self.r.below(10) {
            0..=2 => self.r.pick(KEYWORDS).to_string(),
            3..=5 => self.r.pick(PUNCT).to_string(),
            6 => self.ident(),
            7 => self.int_lit(),
            8 => self.string_lit(),
            _ => self.r.pick(TYPES).to_string(),
        }
    }

    /// Token soup: grammar-free sequences of vocabulary tokens.
    pub fn soup(&mut self) -> String {
        let n = self.r.range(1, 200);
        let mut s = String::new();
        for _ in 0..n {
            s += &self.token();
            s += self.r.pick(&[" ", " ", "", "\n"]);
        }
        s
    }

    /// Pathological inputs: deep nesting and long repetitions (stack depth and slowness).
    pub fn pathological(&mut self) -> String {
        let n = *self.r.pick(&[10usize, 100, 129, 200, 1000, 3000, 10000]);
        let (open, mid, close): (String, String, String) = match self.r.below(22) {
            0 => ("(".into(), "1".into(), ")".into()),
            1 => ("[".into(), "1".into(), "]".into()),
            2 => ("{ ".into(), "1".into(), " }".into()),
            3 => ("\"\\(".into(), "1".into(), ")\"".into()),
            4 => ("f(".into(), "x".into(), ")".into()),
            5 => ("{ x in ".into(), "x".into(), " }".into()),
            6 => ("if true { ".into(), "print(1)".into(), " }".into()),
            7 => ("-".into(), "1".into(), "".into()),
            8 => ("!".into(), "x".into(), "".into()),
            9 => ("x.".into(), "y".into(), "".into()),
            10 => ("[Int: ".into(), "Int".into(), "]".into()),
            11 => ("(".into(), "Int".into(), ") -> Int".into()),
            12 => ("Box<".into(), "Int".into(), ">".into()),
            13 => ("try ".into(), "f()".into(), "".into()),
            14 => ("1 + ".into(), "1".into(), "".into()),
            15 => ("".into(), "x".into(), "!".into()),
            16 => ("".into(), "x".into(), "?".into()),
            17 => ("".into(), "x".into(), "[0]".into()),
            18 => ("".into(), "f".into(), "()".into()),
            19 => ("/*".into(), "".into(), "*/".into()),
            20 => ("x ? ".into(), "1".into(), " : 2".into()),
            _ => (self.token(), String::new(), String::new()),
        };
        let close_too = self.r.chance(4, 5);
        let mut s = String::with_capacity(n * (open.len() + close.len()) + 32);
        s += self.r.pick(&["let v = ", "", "print(", "func f() { ", "let t: "]);
        for _ in 0..n {
            s += &open;
        }
        s += &mid;
        if close_too {
            for _ in 0..n {
                s += &close;
            }
        }
        s.push('\n');
        s
    }
}
