//! Positions and URIs. Spans are byte offsets; LSP positions are (line, character), where a
//! character counts UTF-16 code units unless the client accepted UTF-8 (`Encoding`).

use std::path::{Path, PathBuf};

use super::json::Json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf16,
}

/// Line starts of one text, for converting byte offsets to and from positions.
pub struct LineIndex<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> LineIndex<'a> {
    pub fn new(text: &'a str) -> Self {
        let mut starts = vec![0];
        starts.extend(text.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i + 1));
        LineIndex { text, starts }
    }

    /// The (line, character) of byte offset `off` (clamped to the text, and to a char boundary).
    pub fn position(&self, off: usize, enc: Encoding) -> (u32, u32) {
        let mut off = off.min(self.text.len());
        while !self.text.is_char_boundary(off) {
            off -= 1;
        }
        let line = self.starts.partition_point(|&s| s <= off) - 1;
        let seg = &self.text[self.starts[line]..off];
        let col = match enc {
            Encoding::Utf8 => seg.len(),
            Encoding::Utf16 => seg.chars().map(char::len_utf16).sum(),
        };
        (line as u32, col as u32)
    }

    /// The byte offset of (line, character); past the end of a line is its end.
    #[allow(dead_code)] // used by the diagnostics and navigation requests (later changes)
    pub fn offset(&self, line: u32, character: u32, enc: Encoding) -> usize {
        let Some(&start) = self.starts.get(line as usize) else { return self.text.len() };
        let end = self.starts.get(line as usize + 1).map(|e| e - 1).unwrap_or(self.text.len());
        let line_text = &self.text[start..end];
        let mut units = 0u32;
        for (i, c) in line_text.char_indices() {
            if units >= character {
                return start + i;
            }
            units += match enc {
                Encoding::Utf8 => c.len_utf8() as u32,
                Encoding::Utf16 => c.len_utf16() as u32,
            };
        }
        end
    }

    /// An LSP `Range` for bytes `lo..hi`.
    pub fn range(&self, lo: usize, hi: usize, enc: Encoding) -> Json {
        Json::obj([("start", self.pos_json(lo, enc)), ("end", self.pos_json(hi.max(lo), enc))])
    }

    fn pos_json(&self, off: usize, enc: Encoding) -> Json {
        let (l, c) = self.position(off, enc);
        Json::obj([("line", Json::from(l)), ("character", Json::from(c))])
    }
}

/// `file:///a/b%20c.tswift` → `/a/b c.tswift`. `None` for other schemes.
pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    // an authority (`file://host/…`) other than empty or localhost is not a local file
    let path = if rest.starts_with('/') { rest } else { rest.strip_prefix("localhost")? };
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(v) = path.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    let mut s = String::from_utf8(out).ok()?;
    // `/C:/x` on Windows
    if cfg!(windows) && s.len() > 2 && s.as_bytes()[2] == b':' {
        s.remove(0);
    }
    Some(PathBuf::from(s))
}

/// `/a/b c.tswift` → `file:///a/b%20c.tswift`.
#[allow(dead_code)] // used by the diagnostics and navigation requests (later changes)
pub fn path_to_uri(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file://");
    if !s.starts_with('/') {
        out.push('/');
    }
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_in_both_encodings() {
        let text = "let é = 1\nlet 😀x = 2\n";
        let ix = LineIndex::new(text);
        let x = text.find('x').unwrap();
        assert_eq!(ix.position(x, Encoding::Utf16), (1, 6)); // the emoji is two UTF-16 units
        assert_eq!(ix.position(x, Encoding::Utf8), (1, 8));
        assert_eq!(ix.offset(1, 6, Encoding::Utf16), x);
        assert_eq!(ix.offset(1, 8, Encoding::Utf8), x);
        let eq = text.find('=').unwrap();
        assert_eq!(ix.position(eq, Encoding::Utf16), (0, 6));
        assert_eq!(ix.position(eq, Encoding::Utf8), (0, 7));
        // past the end of a line, and past the last line
        assert_eq!(ix.offset(0, 99, Encoding::Utf16), text.find('\n').unwrap());
        assert_eq!(ix.offset(9, 0, Encoding::Utf16), text.len());
        assert_eq!(ix.position(text.len(), Encoding::Utf16), (2, 0));
        // inside a multi-byte character: its start
        assert_eq!(ix.position(text.find('é').unwrap() + 1, Encoding::Utf8), (0, 4));
    }

    #[test]
    fn uris() {
        assert_eq!(uri_to_path("file:///a/b%20c.tswift").unwrap(), PathBuf::from("/a/b c.tswift"));
        assert_eq!(uri_to_path("file://localhost/x").unwrap(), PathBuf::from("/x"));
        assert_eq!(uri_to_path("untitled:Untitled-1"), None);
        assert_eq!(path_to_uri(Path::new("/a/b c/é.tswift")), "file:///a/b%20c/%C3%A9.tswift");
        let p = Path::new("/tmp/x y/main.tswift");
        assert_eq!(uri_to_path(&path_to_uri(p)).unwrap(), p);
    }
}
