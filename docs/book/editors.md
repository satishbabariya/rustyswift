# Editor setup

`rustyswift lsp` is a language server: it speaks the Language Server Protocol over stdin and stdout,
so any editor with an LSP client can use it. It comes with the `rustyswift` CLI (see the README's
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

- **Completion**: after `.`, the members of the value's type, including the standard library's
  (`Array`, `Dictionary`, `String`, `Int`, `Optional`, …); elsewhere, the names in scope and
  keywords. In a type that adopts a protocol, it offers stubs for the requirements not yet
  implemented.
- **Signature help** for calls of functions, methods and initializers.
- **Find references** and **rename**, across the package.
- **Workspace symbols** ("go to symbol in workspace").
- **Formatting**, of indentation only.
- **Semantic highlighting** of types, functions, properties, parameters and enum cases.

Definition and hover are exact after a check without errors. While the file has unsaved edits,
or its module does not compile, they use the parser instead. Then they find locals, parameters,
members and top-level declarations by name, and hover shows only the types that are written in
the source.

Completion, references and rename work the same way: precise where the compiler's facts apply,
by name otherwise. Without facts, renaming `a.name` when several types declare `name` is refused
as ambiguous; save once the file compiles. Completion keeps using the last successful check's
types while you edit, and does not offer members of Rust types.

Diagnostics are not updated as you type. They come from the file on disk, so save to see them.

## VS Code

The repository has an extension in `editors/vscode`. It is not on the Marketplace yet. It
provides highlighting for `.swift` files and starts `rustyswift lsp`. To install it, you need
Node.js:

```sh
cd editors/vscode
npm install
npx @vscode/vsce package --skip-license
code --install-extension rustyswift-0.1.0.vsix
```

If `rustyswift` is not on your `PATH`, set `rustyswift.path` in the settings to the binary.

## Other editors

Configure the editor's LSP client to run `rustyswift lsp` for files ending in `.swift`. The server
needs no initialization options.

Neovim 0.11 or later:

```lua
vim.filetype.add({ extension = { swift = "rustyswift" } })
vim.lsp.config("rustyswift", { cmd = { "rustyswift", "lsp" }, filetypes = { "rustyswift" }, root_markers = { "rustyswift.toml", ".git" } })
vim.lsp.enable("rustyswift")
```

Helix, in `languages.toml`:

```toml
[language-server.rustyswift]
command = "rustyswift"
args = ["lsp"]

[[language]]
name = "rustyswift"
scope = "source.rustyswift"
file-types = ["swift"]
roots = ["rustyswift.toml"]
comment-token = "//"
language-servers = ["rustyswift"]
```

## Troubleshooting

- **No diagnostics:** save the file. If they still do not appear, run `rustyswift build` (or
  `rustyswiftc file.swift`) in a terminal. The server starts the same `rustyswiftc`, so a broken
  install shows up there too. A compiler crash is reported as one diagnostic on the first line
  of the file.
- **To see the traffic:** start the editor with `RUSTYSWIFT_LSP_LOG=1` in the environment. The
  server then logs every message to its stderr.
- **Temporary files:** checks write to `<cache>/lsp` (the cache is `RUSTYSWIFT_CACHE_DIR`, else
  `$XDG_CACHE_HOME/rustyswift`, `~/.cache/rustyswift`, or `~/Library/Caches/rustyswift` on macOS). Each check removes its own directory when it ends, including when it is
  cancelled. The next server to start removes any directories that a crashed server left behind.
