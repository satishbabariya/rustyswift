# Editor setup

`tswift lsp` is a language server: it speaks the Language Server Protocol over stdin and stdout,
so any editor with an LSP client can use it. It comes with the `tswift` CLI (see the README's
"Install" section), and needs nothing else.

What it gives you:

- **Errors and warnings** when a file is opened or saved. These are the compiler's own
  diagnostics, from a check without code generation:
  - a file in a package's `src/`: the whole module is checked;
  - a test in `tests/`: that file is checked, with the package's dependencies;
  - any other file: that file is checked on its own.

  Dependencies that are out of date are built first. A new save cancels a check that is still
  running.
- **The outline** (document symbols) of the file, updated as you type.
- **Go to definition**, including into a library package's sources.
- **Hover**: the declaration, plus the type the compiler inferred, such as `let q: Point` for
  `let q = p.moved(by: 1)`.

Definition and hover are exact after a check without errors. While the file has unsaved edits,
or its module does not compile, they use the parser instead. Then they find locals, parameters,
members and top-level declarations by name, and hover shows only the types that are written in
the source.

Diagnostics are not updated as you type. They come from the file on disk, so save to see them.

## VS Code

The repository has an extension in `editors/vscode`. It is not on the Marketplace yet. It
provides highlighting for `.tswift` files and starts `tswift lsp`. To install it, you need
Node.js:

```sh
cd editors/vscode
npm install
npx @vscode/vsce package --skip-license
code --install-extension tswift-0.1.0.vsix
```

If `tswift` is not on your `PATH`, set `tswift.path` in the settings to the binary.

## Other editors

Configure the editor's LSP client to run `tswift lsp` for files ending in `.tswift`. The server
needs no initialization options.

Neovim 0.11 or later:

```lua
vim.filetype.add({ extension = { tswift = "tswift" } })
vim.lsp.config("tswift", { cmd = { "tswift", "lsp" }, filetypes = { "tswift" }, root_markers = { "tswift.toml", ".git" } })
vim.lsp.enable("tswift")
```

Helix, in `languages.toml`:

```toml
[language-server.tswift]
command = "tswift"
args = ["lsp"]

[[language]]
name = "tswift"
scope = "source.tswift"
file-types = ["tswift"]
roots = ["tswift.toml"]
comment-token = "//"
language-servers = ["tswift"]
```

## Troubleshooting

- **No diagnostics:** save the file. If they still do not appear, run `tswift build` (or
  `tswiftc file.tswift`) in a terminal. The server starts the same `tswiftc`, so a broken
  install shows up there too. A compiler crash is reported as one diagnostic on the first line
  of the file.
- **To see the traffic:** start the editor with `TSWIFT_LSP_LOG=1` in the environment. The
  server then logs every message to its stderr.
- **Temporary files:** checks write to `<cache>/lsp` (the cache is `TSWIFT_CACHE_DIR`, else
  `$XDG_CACHE_HOME/tswift`, `~/.cache/tswift`, or `~/Library/Caches/tswift` on macOS). Each check removes its own directory when it ends, including when it is
  cancelled. The next server to start removes any directories that a crashed server left behind.
