# LSP sessions

Each directory holds a `session.lsp` script and the files it opens. The script is played against
`tswift lsp`, started in that directory, over its stdin and stdout
(`crates/tswift/tests/lsp_sessions.rs`). `cargo test -p tswift` plays every session except the
ones marked `# needs-compiler`; `tests/lsp/run.sh [filter]` builds `tswiftc` and plays them all.

    # a comment
    -> {"method":"initialize","params":{"capabilities":{}}}
    <- {"id":1,"result":{"capabilities":{"documentSymbolProvider":true}}}
    exit 0

- `-> <json>` sends a message. The runner adds `"jsonrpc":"2.0"` and, for a request (any method
  except `initialized`, `exit`, `textDocument/did…`, `workspace/didChange…` and `$/…`), an `id`:
  1, 2, 3, … in order.
- `<- <json>` waits (up to 30 s) for a message that matches: every field given must be present
  and match, other fields are ignored; arrays must have the same length and match element by
  element; `null` must be present as `null`. Notifications that do not match are skipped; a
  response that does not match fails the session.
- `exit <status>` closes the server's input and expects it to exit with that status.
- `copy <from> <to>` copies a file of the session (to change what is on disk before a save).
- `sleep <ms>` waits.
- `empty <dir>` checks that a directory of the session is empty or missing.
- `# env NAME=value` (anywhere) sets an environment variable of the server; a value starting
  with `./` is a path in the session directory, and `$TSWIFTC` is the runner's `TSWIFTC`.

Each session runs in a scratch copy of its directory (kept when the session fails), with
`TSWIFT_CACHE_DIR` set to `.cache` there.
- `$ROOT` is the session directory as a `file://` URI, `$PATH` its path, and `$TEXT(name)` the
  contents of a file there, escaped for a JSON string.
- `# needs-compiler` (a line of its own) marks a session that runs `tswiftc`.

Run one session: `LSP_SESSION=<name> cargo test -p tswift --test lsp_sessions -- --nocapture`.
