# File-private names shared by several files (#240)

**Decision.** When a top-level declaration is `private` or `fileprivate`, and another file of
the module declares a top-level name that is the same, the declaration is renamed `name__fileN`
(the file's index) before the files are combined (`crates/tswiftc/src/file_private.rs`). This
covers constants, global variables, functions, structs, classes, enums, protocols and type
aliases. Every use of the name in that file is renamed with it. Swift allows such pairs, and
tswift used to report an "invalid redeclaration" for `let`s and global variables. For types, the
index used to merge the two types' members.

**Why a rename before indexing.** Each file is already its own Rust module (`module.rs`), so Rust
would resolve the names per file. But the index and the lowering see one combined file, keyed by
name: the type tables, the hoisted constants (`__g_name`) and the global cells (fields of one
`__TsGlobals` struct). A source-level rename keeps all of those unchanged. Two alternatives were
rejected:
- *Keying every table by (file, name).* It touches every lookup in the lowering.
- *Renaming tokens.* The parser reads identifier text back from the source by span.

**What is renamed.** Within the file, every identifier with the name in a value or type position
is renamed: the declaration itself, expressions, type paths (first segment), pattern bindings,
parameter and closure-parameter names, captures, generic parameters and nested declarations.
Local bindings are renamed too, so shadowing keeps its meaning. The rename leaves these alone:
- member names (`x.name`, member declarations, implicit members `.name`)
- argument labels and enum cases
- the bodies of a type, and of its extensions, that has a member with the name, where a bare
  `name` means `self.name`

**What the user sees.** The suffix is removed wherever a name reaches the user:
- the type name a value prints (`describe.rs`)
- trap labels: global and class-property names (`prop_label`, `global_cell_decl`)
- the qualified class name
- rustc's diagnostics (`diagnostics::text::demangle`)

**Related fixes to #220's global variables**, found while testing this:
- A declaration uses a global when a use of the name comes before any binding of it in that
  declaration. So `count += 1; if let count = …` uses the global, but `func at(_ c: Int)` does
  not. Before, any binding of the name hid every use.
- A global `let` holding a class object (`let ticker = Ticker(); ticker.tick()`) did not compile.
  Every cell now has a `var`'s storage, and `Lcx::global_lets` forbids writes to `let`s
  (assignment, mutating calls, `&x`).
- A global with a Rust keyword's name (`var gen`) broke the generated struct. The fields are now
  raw identifiers.
- Top-level code's bindings are not scoped, so a `for e in …` before `var e = …` made later uses
  of `e` in `main` resolve to the loop variable. The declaration of a cell now ends that.

**Deviations.** An internal declaration and a `private` one with the same name in different files
resolve per file: the private one in its own file, the internal one elsewhere. Swift may instead
report an ambiguous use in the private one's file; tswift always picks the file's own
declaration.
