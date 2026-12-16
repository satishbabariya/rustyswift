//! Mutation of seed programs: byte-, token-, line- and structure-level edits.

use crate::grammar::Gen;
use crate::rng::Rng;

/// Split source into crude tokens (identifier runs, digit runs, whitespace runs, single chars),
/// always on `char` boundaries.
pub fn tokens(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        let class = |c: char| if c.is_alphanumeric() || c == '_' { 1 } else if c.is_whitespace() { 2 } else { 0 };
        let k = class(c);
        let mut end = i + c.len_utf8();
        if k != 0 {
            while let Some(&(j, d)) = it.peek() {
                if class(d) != k {
                    break;
                }
                end = j + d.len_utf8();
                it.next();
            }
        }
        out.push(&s[i..end]);
    }
    out
}

fn char_pos(r: &mut Rng, s: &str) -> usize {
    if s.is_empty() {
        return 0;
    }
    let mut i = r.below(s.len() as u64 + 1) as usize;
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Apply one random mutation.
pub fn mutate_once(g: &mut Gen, src: &str, other: &str) -> String {
    let r = &mut *g.r;
    match r.below(16) {
        // delete a token range
        0 | 1 => {
            let t = tokens(src);
            if t.is_empty() {
                return src.to_string();
            }
            let a = r.below(t.len() as u64) as usize;
            let b = (a + 1 + r.below(8) as usize).min(t.len());
            let mut s: String = t[..a].concat();
            s += &t[b..].concat();
            s
        }
        // insert a vocabulary token
        2 | 3 => {
            let t = tokens(src);
            let at = r.below(t.len() as u64 + 1) as usize;
            let tok = g.token();
            let sep = if g.r.chance(1, 2) { " " } else { "" };
            format!("{}{sep}{tok}{sep}{}", t[..at].concat(), t[at..].concat())
        }
        // replace a token
        4 | 5 => {
            let t = tokens(src);
            if t.is_empty() {
                return src.to_string();
            }
            let at = r.below(t.len() as u64) as usize;
            let tok = g.token();
            format!("{}{tok}{}", t[..at].concat(), t[at + 1..].concat())
        }
        // duplicate a token range
        6 => {
            let t = tokens(src);
            if t.is_empty() {
                return src.to_string();
            }
            let a = r.below(t.len() as u64) as usize;
            let b = (a + 1 + r.below(30) as usize).min(t.len());
            let times = 1 + r.below(4) as usize;
            format!("{}{}{}", t[..b].concat(), t[a..b].concat().repeat(times), t[b..].concat())
        }
        // swap two lines / delete a line / duplicate a line
        7 => {
            let mut lines: Vec<&str> = src.split('\n').collect();
            let n = lines.len() as u64;
            match r.below(3) {
                0 => {
                    let (a, b) = (r.below(n) as usize, r.below(n) as usize);
                    lines.swap(a, b);
                }
                1 if n > 1 => {
                    lines.remove(r.below(n) as usize);
                }
                _ => {
                    let a = r.below(n) as usize;
                    lines.insert(a, lines[a]);
                }
            }
            lines.join("\n")
        }
        // splice lines from another seed
        8 => {
            let ol: Vec<&str> = other.split('\n').collect();
            let a = r.below(ol.len() as u64) as usize;
            let b = (a + 1 + r.below(10) as usize).min(ol.len());
            let mut lines: Vec<&str> = src.split('\n').collect();
            let at = r.below(lines.len() as u64 + 1) as usize;
            for (k, l) in ol[a..b].iter().enumerate() {
                lines.insert(at + k, l);
            }
            lines.join("\n")
        }
        // wrap a region in delimiters (nesting)
        9 => {
            let a = char_pos(r, src);
            let b = a + char_pos(r, &src[a..]);
            let (o, c) = *r.pick(&[("(", ")"), ("[", "]"), ("{", "}"), ("\"\\(", ")\""), ("{ x in ", " }"), ("/*", "*/"), ("f(", ")"), ("#\"", "\"#"), ("\"\"\"\n", "\n\"\"\"")]);
            let k = *r.pick(&[1usize, 1, 2, 5, 50, 200]);
            format!("{}{}{}{}{}", &src[..a], o.repeat(k), &src[a..b], c.repeat(k), &src[b..])
        }
        // truncate
        10 => src[..char_pos(r, src)].to_string(),
        // byte-level edits on a char boundary
        11 | 12 => {
            let a = char_pos(r, src);
            let c = match r.below(6) {
                0 => char::from_u32(r.below(0x80) as u32).unwrap_or('?'),
                1 => *r.pick(&['\u{0}', '\u{feff}', '\u{200b}', '\u{301}', 'é', '🇨', '\u{2028}', '\u{85}', '\r', '\t', '\\', '"', '\'', '`', '#', '$']),
                _ => *r.pick(&['(', ')', '{', '}', '[', ']', '<', '>', ',', ':', '.', '?', '!', '=', '-', '&', '@', ' ', '\n']),
            };
            let mut s = src.to_string();
            if r.chance(1, 2) || a == src.len() {
                s.insert(a, c);
            } else {
                let len = s[a..].chars().next().map_or(0, |c| c.len_utf8());
                s.replace_range(a..a + len, &c.to_string());
            }
            s
        }
        // insert a generated statement / declaration / expression at a line start
        13 => {
            let mut lines: Vec<String> = src.split('\n').map(str::to_string).collect();
            let at = g.r.below(lines.len() as u64 + 1) as usize;
            let new = match g.r.below(3) {
                0 => g.stmt(),
                1 => g.decl(),
                _ => g.expr(),
            };
            lines.insert(at, new);
            lines.join("\n")
        }
        // replace an identifier everywhere (rename / break references)
        14 => {
            let t = tokens(src);
            let ids: Vec<&str> = t.iter().copied().filter(|t| t.chars().next().is_some_and(|c| c.is_alphabetic())).collect();
            if ids.is_empty() {
                return src.to_string();
            }
            let from = *r.pick(&ids);
            let to = g.ident();
            t.iter().map(|t| if *t == from { to.as_str() } else { t }).collect()
        }
        // repeat a fragment many times (size/slowness)
        _ => {
            let a = char_pos(r, src);
            let mut b = a + char_pos(r, &src[a..]).min(64);
            while !src.is_char_boundary(b) {
                b -= 1;
            }
            let k = 1 + r.below(2000) as usize;
            format!("{}{}{}", &src[..b], src[a..b].repeat(k), &src[b..])
        }
    }
}

pub fn mutate(g: &mut Gen, src: &str, other: &str, max_len: usize) -> String {
    let n = 1 + g.r.below(6);
    let mut s = src.to_string();
    for _ in 0..n {
        let t = mutate_once(g, &s, other);
        if t.len() <= max_len {
            s = t;
        }
    }
    s
}
