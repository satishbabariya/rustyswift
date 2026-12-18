//! Tokens produced by the [lexer](crate::lexer).
//!
//! Every token records whether it starts a line (`at_line_start`) and whether it is
//! bound to the characters on its left and right (Swift's operator boundness rule).
//! Operators carry their [`Fixity`], which the lexer derives from that boundness.

use crate::span::Span;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    /// A newline (possibly inside a comment) precedes this token, or it is the first token.
    pub at_line_start: bool,
    /// No whitespace, comment, opening delimiter or separator directly before the token.
    pub left_bound: bool,
    /// No whitespace, comment, closing delimiter or separator directly after the token.
    pub right_bound: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    /// Identifier, including contextual keywords. `escaped` is true for `` `name` ``.
    Ident { name: String, escaped: bool },
    /// A reserved keyword.
    Keyword(Keyword),
    /// `$0`, `$1`, ...
    Dollar(u32),
    /// `\` outside a string: a key path (`\.name`, `\Person.name`)
    Backslash,
    /// `_`
    Underscore,
    /// Integer literal text, `_` removed, prefix kept.
    Int(String),
    /// Float literal text, `_` removed.
    Float(String),
    /// String literal (all forms: plain, multi-line, raw), already decoded.
    Str(Box<StrLit>),
    /// `'a'` (rustyswift extension)
    Char(char),
    /// An operator with its whitespace-derived fixity.
    Op(Op, Fixity),
    /// A custom operator (`<>`, `|>`, `**`): a run of operator characters that is none of the
    /// standard ones, with its whitespace-derived fixity. Its meaning comes from an `operator`
    /// declaration and the operator functions of that name.
    CustomOp(String, Fixity),
    /// `.` (member access / implicit member)
    Period,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Semi,
    Colon,
    At,
    Hash,
    /// Something the lexer could not make sense of (already diagnosed).
    Unknown,
    Eof,
}

/// A decoded string literal.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct StrLit {
    pub segments: Vec<StrSeg>,
    /// `#"..."#` raw string
    pub raw: bool,
    /// `"""` multi-line string
    pub multiline: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StrSeg {
    /// Literal text with escapes decoded.
    Lit(String),
    /// `\( ... )`: the tokens of the interpolated expression (with absolute spans),
    /// terminated by an `Eof` token located at the closing `)`. `span` covers `\(` .. `)`.
    Interp { tokens: Vec<Token>, span: Span },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fixity {
    /// bound on both sides or on neither (`a+b`, `a + b`)
    Binary,
    /// bound on the right only (`-x`, `&x`, `!x`)
    Prefix,
    /// bound on the left only (`x!`, `x?`, `a...`)
    Postfix,
}

macro_rules! define_ops {
    ($($name:ident => $text:literal,)*) => {
        /// The fixed rustyswift operator set (no custom operators).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Op { $($name,)* }

        impl Op {
            /// Length in bytes of the longest operator.
            pub const MAX_LEN: usize = {
                let mut m = 0;
                $(if $text.len() > m { m = $text.len(); })*
                m
            };
            pub fn as_str(self) -> &'static str {
                match self { $(Op::$name => $text,)* }
            }
            pub fn from_text(s: &str) -> Option<Op> {
                match s { $($text => Some(Op::$name),)* _ => None }
            }
        }
    };
}

define_ops! {
    Plus => "+",
    Minus => "-",
    Star => "*",
    Slash => "/",
    Percent => "%",
    Amp => "&",
    Pipe => "|",
    Caret => "^",
    Tilde => "~",
    Bang => "!",
    Shl => "<<",
    Shr => ">>",
    EqEq => "==",
    Ne => "!=",
    Lt => "<",
    Le => "<=",
    Gt => ">",
    Ge => ">=",
    AndAnd => "&&",
    OrOr => "||",
    QuestionQuestion => "??",
    HalfOpen => "..<",
    Closed => "...",
    Assign => "=",
    PlusEq => "+=",
    MinusEq => "-=",
    StarEq => "*=",
    SlashEq => "/=",
    PercentEq => "%=",
    AmpEq => "&=",
    PipeEq => "|=",
    CaretEq => "^=",
    ShlEq => "<<=",
    ShrEq => ">>=",
    Arrow => "->",
    Question => "?",
    AmpPlus => "&+",
    AmpMinus => "&-",
    AmpStar => "&*",
    AmpShl => "&<<",
    AmpShr => "&>>",
    AmpPlusEq => "&+=",
    AmpMinusEq => "&-=",
    AmpStarEq => "&*=",
    Identical => "===",
    NotIdentical => "!==",
    TildeEq => "~=",
}

macro_rules! define_keywords {
    ($($name:ident => $text:literal,)*) => {
        /// Reserved keywords. Contextual keywords (`mutating`, `some`, `get`, ...) are
        /// lexed as identifiers and matched by text in the parser.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Keyword { $($name,)* }

        impl Keyword {
            pub fn as_str(self) -> &'static str {
                match self { $(Keyword::$name => $text,)* }
            }
            pub fn from_text(s: &str) -> Option<Keyword> {
                match s { $($text => Some(Keyword::$name),)* _ => None }
            }
        }
    };
}

define_keywords! {
    As => "as",
    Break => "break",
    Case => "case",
    Catch => "catch",
    Class => "class",
    Continue => "continue",
    Default => "default",
    Defer => "defer",
    Deinit => "deinit",
    Do => "do",
    Else => "else",
    Enum => "enum",
    Extension => "extension",
    Fallthrough => "fallthrough",
    False => "false",
    Fileprivate => "fileprivate",
    For => "for",
    Func => "func",
    Guard => "guard",
    If => "if",
    Import => "import",
    In => "in",
    Init => "init",
    Inout => "inout",
    Internal => "internal",
    Is => "is",
    Let => "let",
    Nil => "nil",
    Operator => "operator",
    Private => "private",
    Protocol => "protocol",
    Public => "public",
    Repeat => "repeat",
    Rethrows => "rethrows",
    Return => "return",
    SelfValue => "self",
    SelfType => "Self",
    Static => "static",
    Struct => "struct",
    Subscript => "subscript",
    Super => "super",
    Switch => "switch",
    Throw => "throw",
    Throws => "throws",
    True => "true",
    Try => "try",
    Typealias => "typealias",
    Var => "var",
    Where => "where",
    While => "while",
}

impl TokenKind {
    /// Short human description used in diagnostics ("found `x`").
    pub fn describe(&self) -> String {
        match self {
            TokenKind::Ident { name, escaped: false } => format!("`{name}`"),
            TokenKind::Ident { name, escaped: true } => format!("`` `{name}` ``"),
            TokenKind::Keyword(k) => format!("keyword `{}`", k.as_str()),
            TokenKind::Dollar(n) => format!("`${n}`"),
            TokenKind::Backslash => "`\\`".into(),
            TokenKind::Underscore => "`_`".into(),
            TokenKind::Int(s) => format!("integer literal `{s}`"),
            TokenKind::Float(s) => format!("float literal `{s}`"),
            TokenKind::Str(_) => "string literal".into(),
            TokenKind::Char(_) => "character literal".into(),
            TokenKind::Op(op, _) => format!("`{}`", op.as_str()),
            TokenKind::CustomOp(op, _) => format!("`{op}`"),
            TokenKind::Eof => "end of file".into(),
            TokenKind::Unknown => "unknown token".into(),
            other => format!("`{}`", other.punct_str().unwrap_or("?")),
        }
    }

    pub fn punct_str(&self) -> Option<&'static str> {
        Some(match self {
            TokenKind::Period => ".",
            TokenKind::LParen => "(",
            TokenKind::RParen => ")",
            TokenKind::LBracket => "[",
            TokenKind::RBracket => "]",
            TokenKind::LBrace => "{",
            TokenKind::RBrace => "}",
            TokenKind::Comma => ",",
            TokenKind::Semi => ";",
            TokenKind::Colon => ":",
            TokenKind::At => "@",
            TokenKind::Hash => "#",
            _ => return None,
        })
    }
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.describe())
    }
}

impl Token {
    pub fn is_op(&self, op: Op) -> bool {
        matches!(self.kind, TokenKind::Op(o, _) if o == op)
    }
    pub fn is_kw(&self, kw: Keyword) -> bool {
        self.kind == TokenKind::Keyword(kw)
    }
    /// A plain (non-escaped) identifier with this text: used for contextual keywords.
    pub fn is_contextual(&self, text: &str) -> bool {
        matches!(&self.kind, TokenKind::Ident { name, escaped: false } if name == text)
    }
    pub fn ident_name(&self) -> Option<&str> {
        match &self.kind {
            TokenKind::Ident { name, .. } => Some(name),
            _ => None,
        }
    }
}

/// The identifier an operator function and its uses are named by: `<>` is `__op_lt_gt`, a
/// prefix `√`-style operator `__opp_…`, a postfix one `__opq_…`.
pub fn operator_fn_name(op: &str, fixity: Fixity) -> String {
    let prefix = match fixity {
        Fixity::Prefix => "__opp",
        Fixity::Postfix => "__opq",
        Fixity::Binary => "__op",
    };
    let mut out = prefix.to_string();
    for c in op.chars() {
        out.push('_');
        match c {
            '<' => out.push_str("lt"),
            '>' => out.push_str("gt"),
            '=' => out.push_str("eq"),
            '+' => out.push_str("plus"),
            '-' => out.push_str("minus"),
            '*' => out.push_str("star"),
            '/' => out.push_str("slash"),
            '%' => out.push_str("pct"),
            '!' => out.push_str("bang"),
            '&' => out.push_str("amp"),
            '|' => out.push_str("bar"),
            '^' => out.push_str("caret"),
            '~' => out.push_str("tilde"),
            '?' => out.push_str("q"),
            '.' => out.push_str("dot"),
            c => out.push_str(&format!("u{:x}", c as u32)),
        }
    }
    out
}

/// The operator an [`operator_fn_name`] names, and its fixity (for diagnostics).
pub fn operator_of_fn_name(name: &str) -> Option<(String, Fixity)> {
    let (fixity, rest) = if let Some(r) = name.strip_prefix("__opp_") {
        (Fixity::Prefix, r)
    } else if let Some(r) = name.strip_prefix("__opq_") {
        (Fixity::Postfix, r)
    } else {
        (Fixity::Binary, name.strip_prefix("__op_")?)
    };
    let mut op = String::new();
    for part in rest.split('_') {
        op.push(match part {
            "lt" => '<',
            "gt" => '>',
            "eq" => '=',
            "plus" => '+',
            "minus" => '-',
            "star" => '*',
            "slash" => '/',
            "pct" => '%',
            "bang" => '!',
            "amp" => '&',
            "bar" => '|',
            "caret" => '^',
            "tilde" => '~',
            "q" => '?',
            "dot" => '.',
            p => char::from_u32(u32::from_str_radix(p.strip_prefix('u')?, 16).ok()?)?,
        });
    }
    Some((op, fixity))
}
