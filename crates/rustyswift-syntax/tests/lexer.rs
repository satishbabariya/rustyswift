//! Lexer tests: boundness/fixity (research §1.8), newlines, literals, strings.

use rustyswift_syntax::lexer::lex;
use rustyswift_syntax::token::{Fixity, Keyword, Op, StrSeg, Token, TokenKind};

fn toks(src: &str) -> Vec<Token> {
    let (t, d) = lex(src);
    assert!(d.is_empty(), "diagnostics for {src:?}: {:?}", d.iter().map(|d| &d.message).collect::<Vec<_>>());
    t
}

/// Compact rendering: operators with fixity, punctuation, identifiers.
fn show(src: &str) -> String {
    toks(src)
        .iter()
        .filter(|t| t.kind != TokenKind::Eof)
        .map(|t| {
            let nl = if t.at_line_start { "\\n" } else { "" };
            let body = match &t.kind {
                TokenKind::Op(op, f) => {
                    let f = match f {
                        Fixity::Binary => "bin",
                        Fixity::Prefix => "pre",
                        Fixity::Postfix => "post",
                    };
                    format!("{}:{f}", op.as_str())
                }
                TokenKind::Ident { name, escaped } => if *escaped { format!("`{name}`") } else { name.clone() },
                TokenKind::Keyword(k) => format!("kw:{}", k.as_str()),
                TokenKind::Int(s) => format!("int:{s}"),
                TokenKind::Float(s) => format!("float:{s}"),
                TokenKind::Dollar(n) => format!("${n}"),
                TokenKind::Underscore => "_".into(),
                TokenKind::Char(c) => format!("char:{c}"),
                TokenKind::Str(_) => "str".into(),
                other => other.punct_str().unwrap_or("?").to_string(),
            };
            format!("{nl}{body}")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn diags(src: &str) -> Vec<String> {
    lex(src).1.into_iter().map(|d| d.message).collect()
}

#[test]
fn boundness_table() {
    // research §1.8 table
    assert_eq!(show("a ? b : c"), "\\na ?:bin b : c");
    assert_eq!(show("a?.b"), "\\na ?:post . b");
    assert_eq!(show("a? .b"), "\\na ?:post . b");
    assert_eq!(show("x!"), "\\nx !:post");
    assert_eq!(show("!x"), "\\n!:pre x");
    assert_eq!(show("a != b"), "\\na !=:bin b");
    assert_eq!(show("f(&x)"), "\\nf ( &:pre x )");
    assert_eq!(show("a & b"), "\\na &:bin b");
    assert_eq!(show("-x"), "\\n-:pre x");
    assert_eq!(show("a - x"), "\\na -:bin x");
    assert_eq!(show("a -x"), "\\na -:pre x");
    assert_eq!(show("a+b"), "\\na +:bin b");
    assert_eq!(show("x\n+ y"), "\\nx \\n+:bin y");
    assert_eq!(show("x\n-y"), "\\nx \\n-:pre y");
}

#[test]
fn postfix_question_and_bang_are_split() {
    assert_eq!(show("x!.y"), "\\nx !:post . y");
    assert_eq!(show("x as? T"), "\\nx kw:as ?:post T");
    assert_eq!(show("try! f()"), "\\nkw:try !:post f ( )");
    assert_eq!(show("Int??"), "\\nInt ?:post ?:post");
    // rustyswift deviation: `x!=y` is not-equal, not force-unwrap + `=`
    assert_eq!(show("x!=y"), "\\nx !=:bin y");
}

#[test]
fn ranges_and_periods() {
    assert_eq!(show("0..<n"), "\\nint:0 ..<:bin n");
    assert_eq!(show("1...5"), "\\nint:1 ...:bin int:5");
    assert_eq!(show("1.5...2.5"), "\\nfloat:1.5 ...:bin float:2.5");
    assert_eq!(show("xs[..<3]"), "\\nxs [ ..<:pre int:3 ]");
    assert_eq!(show("xs[2...]"), "\\nxs [ int:2 ...:post ]");
    assert_eq!(show("a.b"), "\\na . b");
    assert_eq!(show("a+.b"), "\\na +:post . b");
    assert_eq!(show(".foo"), "\\n. foo");
}

#[test]
fn tuple_index_and_floats() {
    assert_eq!(show("t.0.1"), "\\nt . int:0 . int:1");
    assert_eq!(show("1.0"), "\\nfloat:1.0");
    assert_eq!(show("1.foo"), "\\nint:1 . foo");
    assert_eq!(show("1e10 2.5E-3 1_000.000_1"), "\\nfloat:1e10 float:2.5E-3 float:1000.0001");
}

#[test]
fn integer_literals() {
    assert_eq!(show("0x1F 0o17 0b1010 1_000_000"), "\\nint:0x1F int:0o17 int:0b1010 int:1000000");
    assert_eq!(diags("0b102"), vec!["invalid digit `2` in base-2 integer literal"]);
    assert_eq!(diags("0x"), vec!["expected base-16 digits after `0x`"]);
    assert_eq!(diags("12abc"), vec!["invalid suffix `abc` on numeric literal"]);
}

#[test]
fn assignment_whitespace() {
    assert_eq!(show("a = b"), "\\na =:bin b");
    assert_eq!(show("a=b"), "\\na =:bin b");
    assert_eq!(diags("a =b"), vec!["`=` must have consistent whitespace on both sides"]);
    assert_eq!(diags("a= b"), vec!["`=` must have consistent whitespace on both sides"]);
}

#[test]
fn all_fixed_operators() {
    for op in [
        "+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>", "==", "!=", "<", "<=", ">", ">=", "&&", "||", "??", "..<", "...", "=", "+=", "-=",
        "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", "->",
    ] {
        let src = format!("a {op} b");
        let t = toks(&src);
        assert_eq!(t[1].kind, TokenKind::Op(Op::from_text(op).unwrap(), Fixity::Binary), "{op}");
    }
    assert_eq!(show("~x"), "\\n~:pre x");
}

#[test]
fn custom_operators_are_one_token() {
    // (as in Swift: a run of operator characters is one operator, declared or not)
    let (t, d) = lex("a +- b");
    assert!(d.is_empty());
    assert_eq!(t[1].kind, TokenKind::CustomOp("+-".into(), Fixity::Binary));
    let (t, d) = lex("√x • y");
    assert!(d.is_empty());
    assert_eq!(t[0].kind, TokenKind::CustomOp("√".into(), Fixity::Prefix));
    assert_eq!(t[2].kind, TokenKind::CustomOp("•".into(), Fixity::Binary));
}

#[test]
fn identifiers_and_keywords() {
    assert_eq!(show("let x = self"), "\\nkw:let x =:bin kw:self");
    assert_eq!(show("`let` `foo`"), "\\n`let` `foo`");
    assert_eq!(show("mutating some any get"), "\\nmutating some any get");
    assert_eq!(show("$0 $12 $foo _ _x"), "\\n$0 $12 $foo _ _x");
    assert_eq!(show("Self café"), "\\nkw:Self café");
}

#[test]
fn line_start_and_comments() {
    assert_eq!(show("a // c\nb /* x\n y */ c /* z */ d"), "\\na \\nb \\nc d");
    assert_eq!(show("/* /* nested */ still comment */ x"), "\\nx");
    assert_eq!(diags("/* /* */"), vec!["unterminated block comment"]);
    // a comment counts as whitespace for boundness
    assert_eq!(show("a/**/-b"), "\\na -:pre b");
    assert_eq!(show("x-/* */y"), "\\nx -:post y");
}

#[test]
fn spans_are_byte_offsets() {
    let src = "let é = \"ü\" + x";
    let t = toks(src);
    for tok in &t[..t.len() - 1] {
        assert!(src.is_char_boundary(tok.span.lo as usize) && src.is_char_boundary(tok.span.hi as usize));
    }
    assert_eq!(&src[t[1].span.lo as usize..t[1].span.hi as usize], "é");
    assert_eq!(&src[t[3].span.lo as usize..t[3].span.hi as usize], "\"ü\"");
    assert_eq!(&src[t[5].span.lo as usize..t[5].span.hi as usize], "x");
}

fn str_segs(src: &str) -> Vec<StrSeg> {
    let t = toks(src);
    match &t[0].kind {
        TokenKind::Str(s) => s.segments.clone(),
        other => panic!("not a string: {other:?}"),
    }
}

fn lit(s: &str) -> StrSeg {
    StrSeg::Lit(s.into())
}

#[test]
fn string_escapes() {
    assert_eq!(str_segs(r#""a\n\t\\\"\'\0\u{1F600}\u{41}""#), vec![lit("a\n\t\\\"'\0😀A")]);
    assert_eq!(str_segs(r#""""#), vec![lit("")]);
    assert_eq!(diags(r#""\q""#), vec!["invalid escape sequence `\\q`"]);
    assert_eq!(diags("\"abc\nx"), vec!["unterminated string literal"]);
    assert_eq!(diags(r#""\u{110000}""#), vec!["invalid unicode scalar `\\u{110000}`"]);
}

#[test]
fn string_interpolation_tokens_have_absolute_spans() {
    let src = r#"let s = "a\(x + f("y)", 1))b""#;
    let segs = str_segs(&src[8..]); // lex only the literal to get segments
    assert_eq!(segs.len(), 3);
    let t = toks(src);
    let TokenKind::Str(s) = &t[3].kind else { panic!() };
    let StrSeg::Interp { tokens, span } = &s.segments[1] else { panic!() };
    assert_eq!(&src[span.lo as usize..span.hi as usize], r#"\(x + f("y)", 1))"#);
    let texts: Vec<&str> = tokens.iter().filter(|t| t.kind != TokenKind::Eof).map(|t| &src[t.span.lo as usize..t.span.hi as usize]).collect();
    assert_eq!(texts, vec!["x", "+", "f", "(", "\"y)\"", ",", "1", ")"]);
    assert_eq!(tokens.last().unwrap().kind, TokenKind::Eof);
    assert_eq!(tokens[1].kind, TokenKind::Op(Op::Plus, Fixity::Binary));
}

#[test]
fn unterminated_interpolation() {
    assert!(!diags(r#""a\(x""#).is_empty());
    assert!(!diags("\"a\\(x\n)\"").is_empty());
}

#[test]
fn raw_strings() {
    assert_eq!(str_segs(r##"#"a\n"b"#"##), vec![lit("a\\n\"b")]);
    assert_eq!(str_segs(r##"#"a\#n"#"##), vec![lit("a\n")]);
    let segs = str_segs(r##"#"x\#(y)z"#"##);
    assert_eq!(segs.len(), 3);
    assert!(matches!(segs[1], StrSeg::Interp { .. }));
    assert_eq!(str_segs(r###"##"a"#b"##"###), vec![lit("a\"#b")]);
}

#[test]
fn multiline_strings() {
    let src = "\"\"\"\n    hello\n      world\n\n    end\n    \"\"\"";
    assert_eq!(str_segs(src), vec![lit("hello\n  world\n\nend")]);
    // line continuation
    let src = "\"\"\"\n  a \\\n  b\n  \"\"\"";
    assert_eq!(str_segs(src), vec![lit("a b")]);
    // interpolation inside
    let src = "\"\"\"\n  x=\\(x)\n  \"\"\"";
    let segs = str_segs(src);
    assert_eq!(segs[0], lit("x="));
    assert!(matches!(segs[1], StrSeg::Interp { .. }));
    // insufficient indentation
    let src = "\"\"\"\n  a\n b\n  \"\"\"";
    assert_eq!(diags(src), vec!["insufficient indentation of line in multi-line string literal"]);
    assert_eq!(diags("\"\"\"abc\n\"\"\""), vec!["multi-line string literal content must begin on a new line"]);
}

#[test]
fn char_literals() {
    assert_eq!(show("'a' '\\n' 'é'"), "\\nchar:a char:\n char:é");
    assert_eq!(diags("'ab'"), vec!["character literal may only contain one character"]);
    assert_eq!(diags("''"), vec!["empty character literal"]);
}

#[test]
fn keywords_classified() {
    let t = toks("func if guard");
    assert_eq!(t[0].kind, TokenKind::Keyword(Keyword::Func));
    assert_eq!(t[1].kind, TokenKind::Keyword(Keyword::If));
    assert_eq!(t[2].kind, TokenKind::Keyword(Keyword::Guard));
}

#[test]
fn unknown_characters() {
    assert_eq!(diags("a € b"), vec!["unknown character `€`"]);
}

#[test]
fn backslash_starts_a_key_path() {
    let t = toks("\\.name");
    assert_eq!(t[0].kind, TokenKind::Backslash);
    assert_eq!(t[1].kind, TokenKind::Period);
    assert!(diags("\\.name").is_empty());
}
