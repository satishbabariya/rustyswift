//! The LSP base protocol: `Content-Length:` headers, a blank line, then a JSON body.

use std::io::{self, BufRead, Write};

/// Read one message body. `Ok(None)` at a clean end of input (before any header).
pub fn read_message(r: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut len = None;
    let mut first = true;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line)? == 0 {
            return if first { Ok(None) } else { Err(io::Error::new(io::ErrorKind::UnexpectedEof, "end of input inside a header")) };
        }
        first = false;
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("content-length")
        {
            len = Some(value.trim().parse::<usize>().map_err(|_| bad("bad Content-Length"))?);
        }
        // other headers (`Content-Type`) are ignored
    }
    let Some(len) = len else { return Err(bad("a message without Content-Length")) };
    let mut body = vec![0; len];
    r.read_exact(&mut body)?;
    String::from_utf8(body).map(Some).map_err(|_| bad("a message body that is not UTF-8"))
}

/// Write one message with its header, and flush.
pub fn write_message(w: &mut impl Write, body: &str) -> io::Result<()> {
    write!(w, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    w.flush()
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_framed_messages() {
        // two messages in one buffer, an extra header, a non-ASCII body (length in bytes)
        let input = "Content-Length: 2\r\n\r\n{}Content-Type: application/vscode-jsonrpc; charset=utf-8\r\ncontent-length: 8\r\n\r\n\"é😀\"";
        let mut r = io::BufReader::new(input.as_bytes());
        assert_eq!(read_message(&mut r).unwrap().as_deref(), Some("{}"));
        assert_eq!(read_message(&mut r).unwrap().as_deref(), Some("\"é😀\""));
        assert_eq!(read_message(&mut r).unwrap(), None);
    }

    #[test]
    fn rejects_bad_headers() {
        for input in ["Content-Length: x\r\n\r\n", "Foo: 1\r\n\r\n{}", "Content-Length: 5\r\n\r\n{}", "Content-Length: 2\r\n"] {
            let mut r = io::BufReader::new(input.as_bytes());
            assert!(read_message(&mut r).is_err(), "{input:?}");
        }
    }

    #[test]
    fn writes_the_length_in_bytes() {
        let mut out = vec![];
        write_message(&mut out, "\"é\"").unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "Content-Length: 4\r\n\r\n\"é\"");
    }
}
