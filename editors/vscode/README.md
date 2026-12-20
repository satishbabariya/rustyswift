# RustySwift for VS Code

Syntax highlighting for `.swift` files. It also runs the `rustyswift lsp` language server, which
gives you:
- errors and warnings when a file is opened or saved;
- the outline;
- go to definition;
- hover, with the types the compiler inferred;
- completion, including the standard library's members and protocol requirement stubs;
- signature help;
- find references and rename, across the package;
- workspace symbols;
- formatting (indentation only);
- semantic highlighting, on top of the grammar's.

The extension is not published. Install it from this directory. It needs an installed `rustyswift`
(see the main README's "Install" section) and Node.js with npm.

```sh
cd editors/vscode
npm install                       # vscode-languageclient, and the test's dev dependencies
npx @vscode/vsce package --skip-license   # makes rustyswift-0.1.0.vsix
code --install-extension rustyswift-0.1.0.vsix
```

To run it from source instead, open this directory in VS Code, run `npm install`, and press F5. A
second VS Code window opens with the extension loaded.

## Settings

| setting | default | meaning |
|---|---|---|
| `rustyswift.path` | `rustyswift` | the `rustyswift` binary that runs `rustyswift lsp`. The default finds `rustyswift` on `PATH`. |

To see the messages between VS Code and the server, set `RUSTYSWIFT_LSP_LOG=1` in the environment
VS Code starts from. The server logs to its stderr, which appears in the "RustySwift" output channel.

## Files

| file | what it is |
|---|---|
| `package.json`, `package-lock.json` | the manifest. Only these are committed, never `node_modules` |
| `extension.js` | starts `rustyswift lsp` over stdio with `vscode-languageclient` |
| `language-configuration.json` | comments, brackets, auto-closing pairs, indentation |
| `syntaxes/rustyswift.tmLanguage.json` | the TextMate grammar (scope `source.rustyswift`) |
| `.vscodeignore` | keeps the tests out of the packaged `.vsix` |
| `test.sh`, `test/` | the checks below |

## Checks

`./test.sh` is part of the repository's test gate, and it never runs npm. It checks that:
- every JSON file parses;
- `package.json` points at files that exist, and `package-lock.json` matches its dependencies;
- the grammar's keywords match the compiler's. The `reserved-*` rules must list exactly the
  lexer's keywords (`define_keywords!` in `crates/rustyswift-syntax/src/token.rs`). The
  `contextual-*` rules must list exactly the words the parser matches by text, except
  `escaping`, `unknown` and `Sendable`, which the parser only accepts after `@`.

So when you add a keyword to the lexer or the parser, also add it to one of those rules in the
grammar.

After `npm install`, `test.sh` also tokenizes `test/sample.swift` with `vscode-textmate`. It
checks the scopes that `test/tokenize.js` lists.

Contextual keywords such as `get`, `copy` or `final` are ordinary identifiers elsewhere, so the
grammar highlights them only where they act as keywords. For example, `final` is highlighted
only before another word, and `get` only before `{`. Raw strings (`#"…"#`) are highlighted as
plain strings, without interpolation.
