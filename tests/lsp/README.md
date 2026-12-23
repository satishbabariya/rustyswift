# LSP sessions

Each directory holds a `session.lsp` script and the files it opens. The script is played against
`rustyswift lsp`, started in that directory, over its stdin and stdout
(`crates/rustyswift/tests/lsp_sessions.rs`). `cargo test -p rustyswift` plays every session except the
ones marked `# needs-compiler`; `tests/lsp/run.sh [filter]` builds `rustyswiftc` and plays them all.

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
- `<~ <json>` is the same, except that an array in it matches any array that holds its elements
  in that order, among others (for completion lists, references and the like).
- `exit <status>` closes the server's input and expects it to exit with that status.
- `copy <from> <to>` copies a file of the session (to change what is on disk before a save).
- `sleep <ms>` waits.
- `empty <dir>` checks that a directory of the session is empty or missing.
- `# env NAME=value` (anywhere) sets an environment variable of the server; a value starting
  with `./` is a path in the session directory, and `$RUSTYSWIFTC` is the runner's `RUSTYSWIFTC`.

Each session runs in a scratch copy of its directory (kept when the session fails), with
`RUSTYSWIFT_CACHE_DIR` set to `.cache` there.
- `$ROOT` is the session directory as a `file://` URI, `$PATH` its path, and `$TEXT(name)` the
  contents of a file there, escaped for a JSON string.
- `# needs-compiler` (a line of its own) marks a session that runs `rustyswiftc`.

Run one session: `LSP_SESSION=<name> cargo test -p rustyswift --test lsp_sessions -- --nocapture`.
