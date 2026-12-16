//! A dependency-free `proc_macro_derive` for the interop tests (`tests/interop/run.sh`).
//!
//! `#[derive(HelloMacro)]` on a struct or enum generates
//! `fn hello_macro() -> String` ("Hello, Macro! My name is <Type>!") and
//! `fn field_names() -> Vec<String>` (a struct's named fields or an enum's variants).
//! A field or variant named `forbidden` is rejected with `compile_error!` spanned at its name,
//! which checks that the input tokens carry spans that point into the `.tswift` source.
//!
//! `#[traced]` / `#[traced("label")]` on a function is an attribute macro: the function prints
//! `-> <name>` (or `-> label`) when it is called. A function named `forbidden` is rejected with
//! `compile_error!` spanned at its name.

extern crate proc_macro;

use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

#[proc_macro_derive(HelloMacro)]
pub fn hello_macro(input: TokenStream) -> TokenStream {
    let toks: Vec<TokenTree> = input.into_iter().collect();
    // the type name follows `struct` / `enum` / `union`
    let mut name = None;
    let mut body = None;
    let mut is_enum = false;
    for (i, t) in toks.iter().enumerate() {
        if let TokenTree::Ident(id) = t {
            let s = id.to_string();
            if (s == "struct" || s == "enum" || s == "union") && name.is_none() {
                is_enum = s == "enum";
                if let Some(TokenTree::Ident(n)) = toks.get(i + 1) {
                    name = Some(n.clone());
                }
            }
        }
        if let TokenTree::Group(g) = t
            && g.delimiter() == Delimiter::Brace
            && name.is_some()
        {
            body = Some(g.stream());
        }
    }
    let Some(name) = name else {
        return compile_error("HelloMacro: expected a struct, enum or union", Span::call_site());
    };
    let names = body.map(|b| member_names(b, is_enum)).unwrap_or_default();
    for n in &names {
        if n.to_string() == "forbidden" {
            return compile_error("HelloMacro: a member may not be called `forbidden`", n.span());
        }
    }
    let list: Vec<String> = names.iter().map(|n| format!("String::from({:?})", n.to_string())).collect();
    format!(
        "impl {name} {{
            pub fn hello_macro() -> String {{ String::from(\"Hello, Macro! My name is {name}!\") }}
            pub fn field_names() -> Vec<String> {{ vec![{}] }}
        }}",
        list.join(", ")
    )
    .parse()
    .unwrap()
}

#[proc_macro_attribute]
pub fn traced(attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut toks: Vec<TokenTree> = item.into_iter().collect();
    let name = toks.windows(2).find_map(|w| match (&w[0], &w[1]) {
        (TokenTree::Ident(f), TokenTree::Ident(n)) if f.to_string() == "fn" => Some(n.clone()),
        _ => None,
    });
    let Some(name) = name else {
        return compile_error("traced: expected a function", Span::call_site());
    };
    if name.to_string() == "forbidden" {
        return compile_error("traced: a function may not be called `forbidden`", name.span());
    }
    let label = match attr.into_iter().next() {
        Some(TokenTree::Literal(l)) => l.to_string().trim_matches('"').to_string(),
        _ => name.to_string(),
    };
    let Some(pos) = toks.iter().rposition(|t| matches!(t, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace)) else {
        return compile_error("traced: expected a function body", name.span());
    };
    let TokenTree::Group(body) = &toks[pos] else { unreachable!() };
    let print: TokenStream = format!("println!(\"-> {label}\");").parse().unwrap();
    let mut inner = print;
    inner.extend(body.stream());
    let mut g = Group::new(Delimiter::Brace, inner);
    g.set_span(body.span());
    toks[pos] = TokenTree::Group(g);
    toks.into_iter().collect()
}

/// Field names of a braced struct body (`[pub] name: Type,`) or variant names of an enum body.
fn member_names(body: TokenStream, is_enum: bool) -> Vec<Ident> {
    let toks: Vec<TokenTree> = body.into_iter().collect();
    let mut out = vec![];
    let mut at_start = true; // at the start of a member (after `,`)
    let mut depth = 0i32; // `<`/`>` nesting inside types
    for (i, t) in toks.iter().enumerate() {
        match t {
            TokenTree::Punct(p) if p.as_char() == '<' => depth += 1,
            TokenTree::Punct(p) if p.as_char() == '>' => depth -= 1,
            TokenTree::Punct(p) if p.as_char() == ',' && depth == 0 => at_start = true,
            TokenTree::Punct(p) if p.as_char() == '#' => {} // an attribute; its group follows
            TokenTree::Group(_) if at_start => {}
            TokenTree::Ident(id) if at_start => {
                let s = id.to_string();
                if s == "pub" {
                    continue;
                }
                let is_member = if is_enum {
                    true
                } else {
                    matches!(toks.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == ':')
                };
                if is_member {
                    out.push(id.clone());
                    at_start = false;
                }
            }
            _ => {}
        }
    }
    out
}

fn compile_error(msg: &str, span: Span) -> TokenStream {
    let mut lit = Literal::string(msg);
    lit.set_span(span);
    let mut args = Group::new(Delimiter::Parenthesis, TokenTree::Literal(lit).into());
    args.set_span(span);
    let mut ident = Ident::new("compile_error", span);
    ident.set_span(span);
    let mut bang = Punct::new('!', Spacing::Alone);
    bang.set_span(span);
    let mut semi = Punct::new(';', Spacing::Alone);
    semi.set_span(span);
    [TokenTree::Ident(ident), TokenTree::Punct(bang), TokenTree::Group(args), TokenTree::Punct(semi)].into_iter().collect()
}
