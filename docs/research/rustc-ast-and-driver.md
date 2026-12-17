# rustc as a backend for rustyswift: driver callbacks, SourceMap/Span, and `rustc_ast` construction

Scope: everything needed to make the RustySwift parser build a `rustc_ast::Crate` in memory and
hand it to rustc through `rustc_driver`. rustc then does expansion, name resolution,
type checking, borrow checking and codegen. Diagnostics point into the `.swift` file.

**Toolchain this doc targets:** `rustc 1.102.0-nightly (2c3183f9c 2026-12-15)`, which is the
rustup toolchain **`nightly-2026-12-16`**. A nightly is named for the day after its commit
date. Components: `rustc-dev`, `llvm-tools-preview`, `rust-src`. The rustc private API changes
almost every week. Every signature below was checked against this exact commit, and the
snippets were compiled and run (see §9).

**Where the sources are:**
- Sparse checkout: `/tmp/claude-0/s/280570444353/scratchpad/rustsrc/compiler/...`. This doc
  cites these files as `compiler/<crate>/src/<file>:<line>`.
- **The full compiler source for this exact build ships with the `rustc-dev` component:**
  `$(rustc --print sysroot)/lib/rustlib/rustc-src/rust/compiler/` (currently
  `/root/.rustup/toolchains/nightly-2026-12-16-x86_64-unknown-linux-gnu/lib/rustlib/rustc-src/rust/compiler`).
  It includes `rustc_session`, `rustc_ast_pretty`, `rustc_resolve`, `rustc_middle`,
  `rustc_builtin_macros` and the rest, which the sparse checkout does not have. It is
  byte-identical to the sparse checkout for the crates they share. Use it, not docs.rs, when
  something changes.

---

## 0. TL;DR / the recipe that works (verified end-to-end)

```
rustyswift-driver foo.swift [any rustc flags: -o, --crate-type, -C opt-level, --extern ...]
```

1. `main()` calls `rustc_driver::install_ice_hook(..)`, then
   `rustc_driver::catch_with_exit_code(|| rustc_driver::compiler_entrypoint(&args, &mut cb))`.
   **`run_compiler` was renamed:** the public driver entry point is now
   `rustc_driver::compiler_entrypoint` (`compiler/rustc_driver_impl/src/lib.rs:172`).
2. In `Callbacks::config`, replace `config.input` with an **empty Rust stub**:
   `Input::Str { name: FileName::Custom("rustyswift-stub".into()), input: String::new() }`.
   Also set `config.opts.crate_name` (from the .swift file stem) and `config.opts.edition`.
   The driver always runs rustc's own Rust parser on `config.input` *before* any AST callback
   (lib.rs:279). If the input were the `.swift` file, the Rust parser would reject it.
3. In `Callbacks::after_crate_root_parsing(&mut self, compiler, krate: &mut ast::Crate)`:
   - `compiler.sess.source_map().load_file(path)` returns an `Arc<SourceFile>` under
     `FileName::Real`.
   - Lex and parse `sf.src` (the *normalized* text). Make each span
     `Span::new(sf.start_pos + BytePos(lo), sf.start_pos + BytePos(hi), SyntaxContext::root(), None)`.
   - Build the AST with `DUMMY_NODE_ID` everywhere and `tokens: None`.
   - Overwrite `*krate` with your crate, keeping any `krate.attrs` that came from `-Zcrate-attr`.
   - Return `Compilation::Continue`, or report errors with `sess.dcx().struct_span_err(..)`
     and return `Compilation::Stop`.
4. rustc does the rest, including injecting the std prelude, expanding `println!`, linking,
   and `fn main` as the entry point.
5. Build the driver with `#![feature(rustc_private)]`, `extern crate rustc_driver;` and the
   other `extern crate rustc_*`. Add a `build.rs` that writes an rpath to
   `$(rustc --print sysroot)/lib`. Without it the binary only runs under `cargo run`.

The result for `hello.swift` (a type error is shown on the Swift source):

```
error[E0308]: mismatched types
 --> err.swift:4:9
  |
4 |     foo(x)
  |     --- ^ expected `String`, found integer
```

---

## 1. `rustc_driver` / `rustc_interface` API (this version)

### 1.1 `Callbacks` trait — `compiler/rustc_driver_impl/src/lib.rs:120-151`

```rust
pub trait Callbacks {
    /// Called before creating the compiler instance
    fn config(&mut self, _config: &mut interface::Config) {}
    /// Called after parsing the crate root. Submodules are not yet parsed.
    fn after_crate_root_parsing(
        &mut self,
        _compiler: &interface::Compiler,
        _krate: &mut ast::Crate,
    ) -> Compilation { Compilation::Continue }
    fn after_expansion<'tcx>(&mut self, _compiler: &interface::Compiler, _tcx: TyCtxt<'tcx>) -> Compilation { .. }
    fn after_analysis<'tcx>(&mut self, _compiler: &interface::Compiler, _tcx: TyCtxt<'tcx>) -> Compilation { .. }
}
pub enum Compilation { Stop, Continue }   // lib.rs:423, derives PartialEq
```

- `after_crate_root_parsing` gets **`&mut ast::Crate`**, so replacing the whole crate
  (`*krate = ours;`) is supported. This is the hook RustySwift uses.
- `after_expansion` gets a `TyCtxt`. The expanded AST is read-only there:
  `let (_resolver, krate) = tcx.resolver_for_lowering(); let k = &*krate.borrow();`
  (`rustc_middle/src/ty/context.rs:3293`; returns
  `(&Steal<ResolverAstLowering>, &Steal<ast::Crate>)`).

### 1.2 Entry points

```rust
// compiler/rustc_driver_impl/src/lib.rs:172
pub fn compiler_entrypoint(at_args: &[String], callbacks: &mut (dyn Callbacks + Send));
// lib.rs:1402
pub fn catch_with_exit_code<T: Termination>(f: impl FnOnce() -> T) -> ExitCode;
// lib.rs:1471
pub fn install_ice_hook(bug_report_url: &'static str, extra_info: fn(DiagCtxtHandle<'_>));
// lib.rs:1643
pub fn init_rustc_env_logger(early_dcx: &EarlyDiagCtxt);   // honours RUSTC_LOG
pub static USING_INTERNAL_FEATURES: AtomicBool;              // lib.rs:1458
pub use rustc_errors::catch_fatal_errors;                    // lib.rs:35
```

- `at_args[0]` is the program name and is skipped. `@argfile` expansion and all rustc CLI
  parsing happen inside (lib.rs:172-217). The `.swift` path is a "free" argument and becomes
  `Input::File(path)` through `make_input` (lib.rs:383). We then replace it in `config()`.
- The callback object must be `Send`. All compiler work runs on a separate `rustc` thread
  created by `run_in_thread_pool_with_globals` (`rustc_interface/src/util.rs:238`).
- Flow inside `compiler_entrypoint` (lib.rs:219-330):
  build `interface::Config` → `callbacks.config(&mut config)` (238) →
  `interface::run_compiler(config, ..)` (242) → `passes::parse(sess)` (279) → `-Zunpretty`
  handling (282, **this runs before our callback**) → `after_crate_root_parsing` (296) →
  `create_and_enter_global_ctxt(compiler, krate, ..)` (304), which does expansion and
  resolution → `after_expansion` (308) → `full_analysis` → `after_analysis` (328) → codegen
  and link.

### 1.3 Lower level: `rustc_interface::interface::run_compiler`

```rust
// compiler/rustc_interface/src/interface.rs:379
pub fn run_compiler<R: Send>(config: Config, f: impl FnOnce(&Compiler) -> R + Send) -> R;
// interface.rs:37
pub struct Compiler { pub sess: Session, pub codegen_backend: Box<dyn CodegenBackend>, /* pub(crate) ... */ }
```

`tests/ui-fulldeps/run-compiler-twice.rs` shows the manual pipeline:
`passes::parse` → `create_and_enter_global_ctxt(&compiler, krate, |tcx| { full_analysis; finish_and_emit_metadata; Linker::codegen_and_build_linker(..) })`
→ `linker.link(..)`. With this route we could skip the stub entirely and call
`create_and_enter_global_ctxt(compiler, our_krate, ..)` directly (`rustc_interface/src/passes.rs:972`).
The cost is reimplementing CLI parsing, `--print`, output handling and so on.
**Recommendation: use `compiler_entrypoint` plus the stub input.**

### 1.4 `interface::Config` — `compiler/rustc_interface/src/interface.rs:318-375`

```rust
pub struct Config {
    pub opts: config::Options,                 // rustc_session Options; pub fields: crate_name: Option<String>, edition: Edition, ...
    pub crate_cfg: Vec<String>,
    pub crate_check_cfg: Vec<String>,
    pub input: Input,
    pub output_dir: Option<PathBuf>,
    pub output_file: Option<OutFileName>,
    pub ice_file: Option<PathBuf>,
    pub file_loader: Option<Box<dyn FileLoader + Send + Sync>>,
    pub lint_caps: FxHashMap<LintId, Level>,
    pub psess_created: Option<Box<dyn FnOnce(&mut ParseSess) + Send>>,
    pub track_state: Option<Box<dyn FnOnce(&Session) + Send>>,
    pub register_lints: Option<Box<dyn Fn(&Session, &mut LintStore) + Send + Sync>>,
    pub override_queries: Option<fn(&Session, &mut Providers)>,
    pub extra_symbols: Vec<&'static str>,
    pub make_codegen_backend: Option<Box<dyn FnOnce(&EarlySession) -> Box<dyn CodegenBackend> + Send>>,
    pub using_internal_features: &'static std::sync::atomic::AtomicBool,
}
```

`Input` (`rustc_session/src/config.rs:833`):

```rust
pub enum Input {
    File(PathBuf),
    DocTestStr { file: PathBuf, line: isize, input: String },
    Str { name: FileName, input: String },
}
```

**Why the stub, and why `file_loader` does not help.** `passes::parse` (`rustc_interface/src/passes.rs:56-94`)
always runs the Rust parser on `sess.io.input`. Here is what happens with each option:

- `Input::File("foo.swift")`: the Rust parser parses the file and fails with a fatal error.
- A `FileLoader` that returns `""` for the `.swift` path: the SourceMap then holds
  `foo.swift` with **empty** contents. `SourceMap::new_source_file` **deduplicates by
  `FileName`** (`rustc_span/src/source_map.rs:361-383`; `source_file_by_stable_id` returns
  the existing file). A later `load_file` therefore returns the empty file, and diagnostics
  cannot show any source lines.
- `Input::Str { name: FileName::Custom("rustyswift-stub"), input: "" }` **works.** It parses to
  an empty crate, and the stub takes byte positions `0..0`. Then set `opts.crate_name`, because
  `get_crate_name` (`passes.rs:1406`) falls back to `rust_out` for non-file inputs.
  `build_output_filenames` (`rustc_interface/src/util.rs:685-723`) uses `crate_name` as the
  output stem, so `-o` and default output names still behave.

Other `Config` hooks to know about:
- `override_queries`: replace query providers (`providers.queries.mir_borrowck = ..`, see
  `tests/ui-fulldeps/obtain-borrowck.rs`).
- `register_lints`: add custom lints, for example Swift-style ones.
- `psess_created`: get `&mut ParseSess` (and its `SourceMap`) before parsing.
- `file_loader`: a virtual FS, for example to compile an unsaved editor buffer.

### 1.5 Getting the Session / SourceMap / DiagCtxt inside the callback

```rust
let sess: &rustc_session::Session = &compiler.sess;
let sm: &rustc_span::source_map::SourceMap = sess.source_map();   // rustc_session/src/session.rs:355
let dcx = sess.dcx();                                              // DiagCtxtHandle
let attr_ids = &sess.psess.attr_id_generator;                      // AttrIdGenerator, for building attributes
let edition = sess.psess.edition;                                  // or sess.edition()
```

Reporting errors from our parser (`rustc_errors/src/lib.rs:989-1056`):

```rust
sess.dcx().struct_span_err(span, "rustyswift: cannot add these")
    .with_span_label(op_span, "operator here")
    .with_note("a note")
    .emit();                                   // -> ErrorGuaranteed
sess.dcx().span_err(span, "msg");              // one-shot
sess.dcx().span_warn(span, "msg");
sess.dcx().has_errors();                       // Option<ErrorGuaranteed>
sess.dcx().abort_if_errors();
sess.dcx().fatal("msg") / span_fatal(span, "msg")   // -> !
```

After emitting errors, return `Compilation::Stop`. The process exits with status 1 and prints
`error: aborting due to 1 previous error`. This was verified.

---

## 2. Loading the .swift file and building Spans

### 2.1 Loading

```rust
let sf: Arc<SourceFile> = sess.source_map().load_file(&path)?;   // source_map.rs:281
// = file_loader.read_file(path) + FileName::Real(path_mapping.to_real_filename(working_dir, path)) + new_source_file
let text: &str = sf.src.as_deref().unwrap();   // Option<Arc<String>>; Some for local files
let base: BytePos = sf.start_pos;
let len: u32 = sf.normalized_source_len.0;
```

Lower-level alternatives:
- `sm.new_source_file(filename: FileName, src: String) -> Arc<SourceFile>` (source_map.rs:351).
- `FileName` variants (`rustc_span/src/lib.rs:513`): `Real(RealFileName)`, `CfgSpec`, `Anon`,
  `MacroExpansion`, `ProcMacroSourceCode`, `CliCrateAttr`, `Custom(String)`, `DocTest`,
  `InlineAsm`.
- To build a real name from a path:
  `sm.path_mapping().to_real_filename(sm.working_dir(), path)` (source_map.rs:269/273/1193).
- `FileName::Custom(s)` also renders source snippets, shown as `<s>`. Use `Real` so that
  `--remap-path-prefix`, dep-info and the `--> file:line:col` headers behave normally.

`SourceFile` fields (`rustc_span/src/lib.rs:1985`): `name`, `src: Option<Arc<String>>`,
`start_pos: BytePos`, `normalized_source_len: RelativeBytePos`, `unnormalized_source_len`,
`lines`, `multibyte_chars`, `normalized_pos`, `stable_id`, `cnum`, and others.

**Normalization gotcha:** `SourceFile::new` strips a UTF-8 BOM and turns `\r\n` into `\n`
(`normalize_src`, lib.rs:2610-2640). **Lex `sf.src`, not the raw bytes you read from disk.**
Otherwise every byte offset after a CRLF is wrong.

Files are laid out back to back in one global `BytePos` space, with a +1 gap between them
(`register_source_file`, source_map.rs:326-337). Several `.swift` files can each be loaded
with `load_file`, and their spans never collide.

### 2.2 Spans

```rust
use rustc_span::{BytePos, Span, SyntaxContext, DUMMY_SP};
fn span(base: BytePos, lo: usize, hi: usize) -> Span {
    Span::new(base + BytePos(lo as u32), base + BytePos(hi as u32), SyntaxContext::root(), None)
}
```

- `Span::new(lo, hi, ctxt, parent: Option<LocalDefId>)` (`rustc_span/src/span_encoding.rs:374`).
  It swaps `lo` and `hi` if they are reversed. Always pass `parent: None`.
- `BytePos(pub u32)` implements `Add`/`Sub`. `SyntaxContext::root()` (`hygiene.rs:866`) is the
  context of hand-written source. It is what the real parser uses, so names in our AST resolve
  exactly like user-written Rust. Its edition is `sess.edition()`.
- Helpers on `Span`: `lo()`, `hi()`, `with_lo`, `with_hi`, `with_ctxt`, `to(other)` (the
  union), `shrink_to_lo()`, `shrink_to_hi()`, `data()`.
- `DUMMY_SP` (`span_encoding.rs:367`) is `0..0` in the root context. Its position falls in the
  stub file, so diagnostics on it show no source. Avoid it in user-visible nodes.
- `Spanned<T>` and `respan(sp, t)` live at the **crate root**: `rustc_span::{Spanned, respan}`
  (lib.rs:102/107). `rustc_span::source_map::{Spanned, respan}` is now private.
- `Ident::new(Symbol, Span)` and `Ident::from_str_and_span(&str, Span)` are at
  `rustc_span/src/symbol.rs:2533/2562`. `Symbol::intern(&str)` is at symbol.rs:2789.
  Keywords: `rustc_span::kw::{SelfLower, SelfUpper, PathRoot /* "{{root}}" for ::paths */, True, False, Underscore, ...}`,
  and `rustc_span::sym::*` for common names.

**Thread/global gotcha:** `Symbol::intern`, and `Span::new` for spans that do not fit inline,
use the scoped-TLS `SESSION_GLOBALS`. Calling them outside the compiler thread panics with
`cannot access a scoped thread local variable without calling 'set' first` (verified). Build
the AST inside the callback. For unit tests of the lowering code, wrap the code in
`rustc_span::create_session_globals_then(edition, &[], None, || ..)` (`rustc_span/src/lib.rs:149`).

---

## 3. `rustc_ast` construction (exact current field lists)

Imports used by the verified examples:

```rust
#![feature(rustc_private)]
extern crate rustc_ast; extern crate rustc_ast_pretty; extern crate rustc_driver;
extern crate rustc_interface; extern crate rustc_session; extern crate rustc_span;
extern crate thin_vec;   // thin_vec is in the sysroot; no Cargo dep needed
use rustc_ast::*;        // ast::* is re-exported at the crate root (rustc_ast/src/lib.rs:39)
use rustc_ast::token::{self, Delimiter, IdentKind, LitKind, TokenKind};
use rustc_ast::tokenstream::{DelimSpan, DelimSpacing, Spacing, TokenStream, TokenTree};
use rustc_span::{Ident, Span, Symbol, SyntaxContext, BytePos, FileName, kw, sym, respan};
use thin_vec::{ThinVec, thin_vec};
```

### 3.0 Global conventions

| Thing | Current state (this nightly) |
|---|---|
| **`P<T>`** | **Gone.** There is no `rustc_ast::ptr` module (lib.rs:27-37). Every pointer is a plain **`Box<T>`** (`ast.rs` has 191 `Box<` uses). |
| `ThinVec<T>` | Used for nearly all node lists (`thin_vec::ThinVec`, macro `thin_vec![]`). |
| `NodeId` | Always `DUMMY_NODE_ID` (`rustc_ast::node_id`, re-exported at ast.rs:386). The expander gives out real ids (`rustc_expand/src/expand.rs:1203-1215` `assign_id!`, `visit_id` 2600-2605). There is only a `debug_assert_eq!(id, DUMMY_NODE_ID)`, so in release rustc a non-dummy id is silently accepted (verified) but may collide. **Never** set real ids. The `Crate.id` must also be `DUMMY_NODE_ID`; the expander asserts it becomes `CRATE_NODE_ID` (expand.rs:463). |
| `tokens` | `tokens: Option<LazyTokenStream>`: use `None`. Only `Item`, `Expr`, `Local`, `MacCallStmt`, `NormalAttr` still have the field. **`Ty`, `Pat`, `Path`, `Block`, `Stmt`, `Visibility` no longer have `tokens`.** See §5.4 for when `None` panics. |
| `AttrVec` | `ThinVec<Attribute>` (ast.rs:3467). Use `AttrVec::new()`. |
| `Visibility` | `{ kind: VisibilityKind, span }` with `VisibilityKind::{Public, Restricted{path,id,shorthand}, Inherited}` (ast.rs:3810-3820). No tokens. |
| `Safety` | `Unsafe(Span) \| Safe(Span) \| Default` (ast.rs:3160). Use `Safety::Default`. |
| `Defaultness` | `Implicit \| Default(Span) \| Final(Span)` (ast.rs:3200). Use `Defaultness::Implicit`. |
| `Const` | `Yes(Span) \| No` (ast.rs:3192). |
| `Mutability`, `Movability`, `Pinnedness` | Re-exported from `rustc_ast_ir` (ast.rs:27): `Mutability::{Not, Mut}`, `Movability::{Movable, Static}`. |
| `is_placeholder` | Always `false`. |

### 3.1 Crate — ast.rs:558

```rust
pub struct Crate { pub id: NodeId, pub attrs: AttrVec, pub items: ThinVec<Box<Item>>, pub spans: ModSpans, pub is_placeholder: bool }
pub struct ModSpans { pub inner_span: Span, pub inject_use_span: Span }      // ast.rs:3332
```

Set `inner_span` to the whole `.swift` file. `expand_crate` uses
`span_to_filename(krate.spans.inner_span)` to pick the base directory for `mod`
(expand.rs:448-460). `inject_use_span` should be `inner_span.shrink_to_lo()`; it is where
"add a `use`" suggestions go.

Submodules: `ItemKind::Mod(Safety, Ident, ModKind)`, with
`ModKind::Loaded(ThinVec<Box<Item>>, Inline, ModSpans)` and
`Inline::{Yes, No { had_parse_error: Result<(), ErrorGuaranteed> }}` (ast.rs:3314-3329).
For a file module use `Inline::No { had_parse_error: Ok(()) }`.

### 3.2 Item / ItemKind — ast.rs:3937, 4375

```rust
pub struct Item<K = ItemKind> {
    pub attrs: AttrVec, pub id: NodeId, pub span: Span, pub vis: Visibility,
    pub kind: K, pub tokens: Option<LazyTokenStream>,
}
pub type AssocItem = Item<AssocItemKind>;   // ast.rs:4567
pub enum ItemKind {
    ExternCrate(Option<Symbol>, Ident),
    Use(UseTree),
    Static(Box<StaticItem>),
    Const(Box<ConstItem>),
    ConstBlock(ConstBlockItem),
    Fn(Box<Fn>),
    Mod(Safety, Ident, ModKind),
    ForeignMod(ForeignMod), GlobalAsm(Box<InlineAsm>),
    TyAlias(Box<TyAlias>),
    Enum(Ident, Generics, EnumDef),
    Struct(Ident, Generics, VariantData),
    Union(Ident, Generics, VariantData),
    Trait(Box<Trait>), TraitAlias(Box<TraitAlias>),
    Impl(Impl),                                  // NOT boxed
    MacCall(Box<MacCall>), MacroDef(Ident, MacroDef),
    Delegation(Box<Delegation>), DelegationMac(Box<DelegationMac>),
    TestBinderConstraints(Box<TestBinderConstraints>),
}
pub enum AssocItemKind { Const(Box<ConstItem>), Fn(Box<Fn>), Type(Box<TyAlias>), MacCall(Box<MacCall>),
                         Delegation(Box<Delegation>), DelegationMac(Box<DelegationMac>) }   // ast.rs:4577
```

The item's `Ident` lives **inside** the kind (`Fn.ident`, `Struct(Ident, ..)`, ...).
`Item` has no `ident` field.

**Fn** (ast.rs:4151) and its parts:

```rust
pub struct Fn {
    pub defaultness: Defaultness, pub ident: Ident, pub generics: Generics, pub sig: FnSig,
    pub contract: Option<Box<FnContract>>, pub define_opaque: Option<ThinVec<(NodeId, Path)>>,
    pub body: Option<Box<Block>>, pub eii_impl: Option<Box<EiiImpl>>,
}
pub struct FnSig { pub header: FnHeader, pub decl: Box<FnDecl>, pub span: Span }                  // 2385
pub struct FnHeader { pub constness: Const, pub coroutine_marker: Option<CoroutineMarker>,        // 4019
                      pub safety: Safety, pub ext: Extern }      // Extern::{None, Implicit(Span), Explicit(StrLit, Span)}
pub struct FnDecl { pub inputs: ThinVec<Param>, pub output: FnRetTy }                              // 3110
pub enum FnRetTy { Default(Span), Ty(Box<Ty>) }                                                    // 3294
pub struct Param { pub attrs: AttrVec, pub ty: Box<Ty>, pub pat: Box<Pat>, pub id: NodeId,         // 2972
                   pub span: Span, pub is_placeholder: bool, pub has_const_keyword: bool }
// async fn: coroutine_marker = Some(CoroutineMarker { kind: CoroutineKind::Async, span, closure_id: DUMMY_NODE_ID, return_impl_trait_id: DUMMY_NODE_ID })
```

`self` parameters: use `Param::from_self(attrs, respan(sp, SelfKind::Region(None, Mutability::Not)), Ident::new(kw::SelfLower, sp))`
(ast.rs:3048). It builds `TyKind::Ref(None, TyKind::ImplicitSelf)` with an ident pattern
`self`. The `SelfKind` variants are `Value(Mutability)`, `Region(Option<Lifetime>, Mutability)`,
`Pinned(..)` and `Explicit(Box<Ty>, Mutability)` (ast.rs:2988).

**Generics** (ast.rs:443-521):

```rust
pub struct Generics { pub params: ThinVec<GenericParam>, pub where_clause: WhereClause, pub span: Span }
pub struct WhereClause { pub has_where_token: bool, pub predicates: ThinVec<WherePredicate>, pub span: Span }
pub struct GenericParam { pub id: NodeId, pub ident: Ident, pub attrs: AttrVec, pub bounds: GenericBounds,
                          pub is_placeholder: bool, pub kind: GenericParamKind, pub colon_span: Option<Span> }
pub enum GenericParamKind { Lifetime, Type { default: Option<Box<Ty>> }, Const { ty: Box<Ty>, span: Span, default: Option<AnonConst> } }
pub type GenericBounds = ThinVec<GenericBound>;
pub enum GenericBound { Trait(PolyTraitRef), Outlives(Lifetime), Use(ThinVec<PreciseCapturingArg>, Span) }   // 405
pub struct PolyTraitRef { pub bound_generic_params: ThinVec<GenericParam>, pub modifiers: TraitBoundModifiers,   // 3774
                          pub trait_ref: TraitRef, pub span: Span, pub parens: Parens /* Parens::No */ }
pub struct TraitRef { pub path: Path, pub ref_id: NodeId }                                                       // 3761
// TraitBoundModifiers::NONE is a const.
```

**Struct / Enum** (ast.rs:3354-3378, 3855-3915):

```rust
pub enum VariantData { Struct { fields: ThinVec<FieldDef>, recovered: Recovered /* ::No */ },
                       Tuple(ThinVec<FieldDef>, NodeId), Unit(NodeId) }
pub struct FieldDef { pub attrs: AttrVec, pub id: NodeId, pub span: Span, pub vis: Visibility,
                      pub extras: Option<Box<FieldDefExtras>> /* None */, pub ident: Option<Ident> /* None for tuple fields */,
                      pub ty: Box<Ty>, pub is_placeholder: bool }
pub struct EnumDef { pub variants: ThinVec<Variant> }
pub struct Variant { pub attrs: AttrVec, pub id: NodeId, pub span: Span, pub vis: Visibility, pub ident: Ident,
                     pub data: VariantData, pub disr_expr: Option<AnonConst>, pub is_placeholder: bool }
```

**Impl / Trait** (ast.rs:4086-4139):

```rust
pub struct Impl { pub generics: Generics, pub constness: Const, pub of_trait: Option<Box<TraitImplHeader>>,
                  pub self_ty: Box<Ty>, pub items: ThinVec<Box<AssocItem>> }
pub struct TraitImplHeader { pub defaultness: Defaultness, pub safety: Safety, pub polarity: ImplPolarity /* ::Positive */, pub trait_ref: TraitRef }
pub struct Trait { pub impl_restriction: ImplRestriction, pub constness: Const, pub safety: Safety, pub is_auto: IsAuto /* ::No */,
                   pub ident: Ident, pub generics: Generics, pub bounds: GenericBounds, pub items: ThinVec<Box<AssocItem>> }
pub struct ImplRestriction { pub kind: RestrictionKind /* ::Unrestricted */, pub span: Span }      // 3829
```

**Use / Const** (ast.rs:3382-3445, 4259):

```rust
pub struct UseTree { pub prefix: Path, pub kind: UseTreeKind }
pub enum UseTreeKind { Simple(Option<Ident> /* rename */), Nested { items: ThinVec<UseTreeAndId>, span: Span }, Glob(Span) }
pub struct UseTreeAndId { pub inner: UseTree, pub id: NodeId }
pub struct ConstItem { pub defaultness: Defaultness, pub ident: Ident, pub generics: Generics, pub ty: Box<Ty>,
                       pub body: Option<Box<Expr>>, pub define_opaque: Option<ThinVec<(NodeId, Path)>> }
```

### 3.3 Types — ast.rs:2487, 2559

```rust
pub struct Ty { pub id: NodeId, pub kind: TyKind, pub span: Span }     // no tokens
pub enum TyKind {
    Slice(Box<Ty>), Array(Box<Ty>, AnonConst), Ptr(Box<Ty>, Mutability),
    Ref(Option<Lifetime>, Box<Ty>, Mutability), PinnedRef(..), FnPtr(Box<FnPtrTy>), UnsafeBinder(..),
    Never, Tup(ThinVec<Box<Ty>>), Path(Option<Box<QSelf>>, Path),
    TraitObject(GenericBounds, TraitObjectSyntax), ImplTrait(NodeId, GenericBounds),
    Paren(Box<Ty>), Infer /* `_` */, ImplicitSelf, MacCall(Box<MacCall>), CVarArgs,
    Pat(..), FieldOf(..), View(..), Gca(..), Dummy, Err(ErrorGuaranteed),
}
```

Swift `Int` maps to `TyKind::Path(None, path(["i64"]))`, `[T]` to `Vec<T>`, and `(A, B)` to
`TyKind::Tup`. `()` is `TyKind::Tup(ThinVec::new())`.

### 3.4 Paths — ast.rs:94-372

```rust
pub struct Path { pub span: Span, pub segments: ThinVec<PathSegment> }           // NO tokens field anymore
pub struct PathSegment { pub ident: Ident, pub id: NodeId, pub args: Option<Box<GenericArgs>> }
pub enum GenericArgs { AngleBracketed(AngleBracketedArgs), Parenthesized(ParenthesizedArgs), ParenthesizedElided(Span) }
pub struct AngleBracketedArgs { pub span: Span, pub args: ThinVec<AngleBracketedArg> }
pub enum AngleBracketedArg { Arg(GenericArg), Constraint(AssocItemConstraint) }
pub enum GenericArg { Lifetime(Lifetime), Type(Box<Ty>), Const(AnonConst) }
pub struct Lifetime { pub id: NodeId, pub ident: Ident }   // ident name includes the quote: "'a"
pub struct QSelf { pub ty: Box<Ty>, pub path_span: Span, pub position: usize }
// helpers: Path::from_ident(ident) (ast.rs:140), PathSegment::from_ident(ident) (ast.rs:241)
```

- A global path (`::std::..`) starts with a segment whose ident is `kw::PathRoot`
  (`"{{root}}"`).
- The same `Path` type is used for expression paths. Turbofish is just `args` on a segment;
  there is no separate syntax node.
- **An empty `segments` ICEs** in resolve (verified, `rustc_resolve/src/late/diagnostics.rs:419`).

### 3.5 Expressions — ast.rs:1449, 1773

```rust
pub struct Expr { pub id: NodeId, pub kind: ExprKind, pub span: Span, pub attrs: AttrVec, pub tokens: Option<LazyTokenStream> }
pub enum ExprKind {
    Array(ThinVec<Box<Expr>>), ConstBlock(AnonConst),
    Call(Box<Expr>, ThinVec<Box<Expr>>),
    MethodCall(Box<MethodCall>),
    Tup(ThinVec<Box<Expr>>),
    Binary(BinOp, Box<Expr>, Box<Expr>),          // BinOp = Spanned<BinOpKind>   (ast.rs:1142)
    Unary(UnOp, Box<Expr>),                       // UnOp::{Deref, Not, Neg}
    Move(Box<Expr>, Span),
    Lit(token::Lit),                              // NOTE: token::Lit, not ast::LitKind
    Cast(Box<Expr>, Box<Ty>), Type(Box<Expr>, Box<Ty>),
    Let(Box<Pat>, Box<Expr>, Span, Recovered),    // only valid inside if/while conditions and && chains
    If(Box<Expr>, Box<Block>, Option<Box<Expr>>), // else = ExprKind::Block or ExprKind::If
    While(Box<Expr>, Box<Block>, Option<Label>),
    ForLoop(Box<ForLoop>),
    Loop(Box<Block>, Option<Label>, Span),
    Match(Box<Expr>, ThinVec<Arm>, MatchKind),    // MatchKind::Prefix
    Closure(Box<Closure>),
    Block(Box<Block>, Option<Label>),
    Gen(..), Await(Box<Expr>, Span), Use(Box<Expr>, Span), TryBlock(Box<Block>, Option<Box<Ty>>),
    Assign(Box<Expr>, Box<Expr>, Span),           // span of `=`
    AssignOp(AssignOp, Box<Expr>, Box<Expr>),     // AssignOp = Spanned<AssignOpKind>  (ast.rs:1211)
    Field(Box<Expr>, Ident),                      // tuple field: Ident "0","1",...
    Index(Box<Expr>, Box<Expr>, Span),            // span of brackets
    Range(Option<Box<Expr>>, Option<Box<Expr>>, RangeLimits),   // HalfOpen | Closed
    Underscore,
    Path(Option<Box<QSelf>>, Path),
    AddrOf(BorrowKind, Mutability, Box<Expr>),    // BorrowKind::Ref
    Break(Option<Label>, Option<Box<Expr>>), Continue(Option<Label>), Ret(Option<Box<Expr>>),
    InlineAsm(..), OffsetOf(..), RawHandle(..),
    MacCall(Box<MacCall>),
    Struct(Box<StructExpr>),
    Repeat(Box<Expr>, AnonConst), Paren(Box<Expr>), Try(Box<Expr>), Yield(YieldKind), Yeet(..), Become(..),
    IncludedBytes(ByteSymbol), FormatArgs(Box<FormatArgs>), UnsafeBinderCast(..), Gca(..), Rescope(..),
    Err(ErrorGuaranteed), Dummy,
}
pub struct MethodCall { pub seg: PathSegment, pub receiver: Box<Expr>, pub args: ThinVec<Box<Expr>>, pub span: Span }  // 1735
pub struct ForLoop { pub pat: Box<Pat>, pub iter: Box<Expr>, pub body: Box<Block>, pub label: Option<Label>, pub kind: ForLoopKind /* ::For */ } // 1692
pub struct Closure { pub binder: ClosureBinder /* ::NotPresent */, pub capture_clause: CaptureBy /* ::Ref or ::Value{move_kw} */,
                     pub constness: Const, pub coroutine_marker: Option<CoroutineMarker>, pub movability: Movability,
                     pub fn_decl: Box<FnDecl>, pub body: Box<Expr>, pub fn_decl_span: Span, pub fn_arg_span: Span }   // 1701
pub struct StructExpr { pub qself: Option<Box<QSelf>>, pub path: Path, pub fields: ThinVec<ExprField>, pub rest: StructRest /* ::None */ } // 1764
pub struct ExprField { pub attrs: AttrVec, pub id: NodeId, pub span: Span, pub ident: Ident, pub expr: Box<Expr>,
                       pub is_shorthand: bool, pub is_placeholder: bool }   // 1412
pub struct Arm { pub attrs: AttrVec, pub pat: Box<Pat>, pub guard: Option<Box<Guard>>, pub body: Option<Box<Expr>>,
                 pub span: Span, pub id: NodeId, pub is_placeholder: bool }   // 1397
pub struct Guard { pub cond: Expr /* by value! */, pub span_with_leading_if: Span }   // 4280
pub struct Label { pub ident: Ident }   // ident "'outer"
```

- `BinOpKind` (ast.rs:987): `Add, Sub, Mul, Div, Rem, And, Or, BitXor, BitAnd, BitOr, Shl, Shr, Eq, Lt, Le, Ne, Ge, Gt`.
- `AssignOpKind` (ast.rs:1165): `AddAssign` through `ShrAssign`.
- Build operators with `respan(op_span, BinOpKind::Add)`.
- **Parentheses:** the AST is a tree, so `ExprKind::Paren` is not needed for precedence. The
  pretty-printer adds parentheses where needed.

**Literals** (`token::Lit`, `rustc_ast/src/token.rs:189-215`):

```rust
pub struct Lit { pub kind: LitKind, pub symbol: Symbol, pub suffix: Option<Symbol> }  // Lit::new(kind, symbol, suffix)
pub enum LitKind { Bool, Byte, Char, Integer, Float, Str, StrRaw(u8), ByteStr, ByteStrRaw(u8), CStr, CStrRaw(u8), Err(ErrorGuaranteed) }
```

`symbol` is the **source text of the literal without quotes or suffix**, still escaped:

| Literal | Construction |
|---|---|
| `42`, `1_000`, `0xFF` | `Lit::new(Integer, sym("42"), None)` |
| `42u8` | `Lit::new(Integer, sym("42"), Some(sym("u8")))` |
| `1.5` | `Lit::new(Float, sym("1.5"), None)` |
| `true` | `Lit::new(Bool, kw::True, None)`. The symbol must be `true` or `false`; anything else **ICEs** (`assert!(symbol.is_bool_lit())`, `rustc_ast/src/util/literal.rs:81`, verified). |
| `"a\"b\n"` | `Lit::new(Str, sym(r#"a\"b\n"#), None)`. The escapes must be valid Rust escapes, or it **ICEs** at lowering (`literal.rs:100-125`; char/byte at 84-93). Swift escapes `\0 \\ \t \n \r \" \' \u{..}` are all valid Rust. |
| `'c'` | `Lit::new(Char, sym("c"), None)` |

The value is checked in AST→HIR lowering (`LitKind::from_token_lit`, called from
`rustc_ast_lowering/src/expr.rs:639`). A malformed integer such as `"12abc"` produces a normal
error, not an ICE (verified).

### 3.6 Statements, locals, blocks — ast.rs:620, 1247-1367

```rust
pub struct Block { pub stmts: ThinVec<Stmt>, pub id: NodeId, pub rules: BlockCheckMode /* ::Default */, pub span: Span }  // no tokens
pub struct Stmt { pub id: NodeId, pub kind: StmtKind, pub span: Span }
pub enum StmtKind { Let(Box<Local>), Item(Box<Item>), Expr(Box<Expr>) /* no semicolon: tail expr */,
                    Semi(Box<Expr>), Empty, MacCall(Box<MacCallStmt>) }
pub struct MacCallStmt { pub mac: Box<MacCall>, pub style: MacStmtStyle /* Semicolon|Braces|NoBraces */, pub attrs: AttrVec, pub tokens: Option<LazyTokenStream> }
pub struct Local { pub id: NodeId, pub super_: Option<Span> /* None */, pub pat: Box<Pat>, pub ty: Option<Box<Ty>>,
                   pub kind: LocalKind, pub span: Span, pub colon_sp: Option<Span>, pub attrs: AttrVec, pub tokens: Option<LazyTokenStream> }
pub enum LocalKind { Decl, Init(Box<Expr>), InitElse(Box<Expr>, Box<Block>) }
```

Swift `guard let x = opt else { return }` maps directly to `Local { pat: Some(x), kind: InitElse(opt, else_block) }`.
A macro used as the block's value is `StmtKind::Expr(ExprKind::MacCall)`, not
`StmtKind::MacCall`.

### 3.7 Patterns — ast.rs:633-965

```rust
pub struct Pat { pub id: NodeId, pub kind: PatKind, pub span: Span }   // no tokens
pub enum PatKind {
    Missing, Wild,
    Ident(BindingMode, Ident, Option<Box<Pat>>),                        // x, mut x, ref x, x @ p
    Struct(Option<Box<QSelf>>, Path, ThinVec<PatField>, PatFieldsRest),  // PatFieldsRest::{Rest(Span), Recovered(..), None}
    TupleStruct(Option<Box<QSelf>>, Path, ThinVec<Pat>),               // NOTE: ThinVec<Pat>, not Box<Pat>
    Or(ThinVec<Pat>), Path(Option<Box<QSelf>>, Path), Tuple(ThinVec<Pat>),
    Deref(Box<Pat>), Ref(Box<Pat>, Pinnedness, Mutability), Expr(Box<Expr>) /* literal patterns */,
    Range(Option<Box<Expr>>, Option<Box<Expr>>, Spanned<RangeEnd>), Slice(ThinVec<Pat>),
    Rest, Never, Guard(Box<Pat>, Box<Guard>), Paren(Box<Pat>), MacCall(Box<MacCall>), Err(ErrorGuaranteed),
}
pub struct BindingMode(pub ByRef, pub Mutability);   // consts: BindingMode::NONE, MUT, REF, REF_MUT, ... (ast.rs:826-840)
pub struct PatField { pub ident: Ident, pub pat: Box<Pat>, pub is_shorthand: bool, pub attrs: AttrVec,
                      pub id: NodeId, pub span: Span, pub is_placeholder: bool }
```

A **literal pattern** is `PatKind::Expr(Box<Expr>)` whose `ExprKind::Lit(..)` holds the
literal. Negative literals use `Unary(Neg, Lit)`. There is no `PatKind::Lit`.

### 3.8 Macro calls and token streams

```rust
pub struct MacCall { pub path: Path, pub args: Box<DelimArgs> }                                // ast.rs:2099
pub struct DelimArgs { pub dspan: DelimSpan, pub delim: Delimiter, pub tokens: TokenStream }   // ast.rs:2147, never Invisible
pub struct DelimSpan { pub open: Span, pub close: Span }   // DelimSpan::from_pair(open, close) / from_single(sp)  (tokenstream.rs:1055)
pub enum TokenTree { Token(Token, Spacing), Delimited(DelimSpan, DelimSpacing, Delimiter, TokenStream) }   // tokenstream.rs:30
// TokenTree::token_alone(kind, span) / token_joint(..) / token_joint_hidden(..) (tokenstream.rs:70-82)
// TokenStream::new(Vec<TokenTree>) (tokenstream.rs:624); also FromIterator<TokenTree>
pub struct Token { pub kind: TokenKind, pub span: Span }
// TokenKind::lit(LitKind::Str, sym, None), TokenKind::Ident(sym, IdentKind::Normal), TokenKind::Comma, EqEq, OpenParen... (token.rs:391-547)
// IdentKind::{Normal, Raw, ForcedKeyword}   (replaces the old IdentIsRaw)
pub enum Delimiter { Parenthesis, Brace, Bracket, Invisible(InvisibleOrigin) }   // token.rs:126
```

Inside a `DelimArgs`, the delimiters are implicit: do not put `OpenParen` or `CloseParen`
tokens in it. Nested groups are `TokenTree::Delimited`. A multi-character operator is a
**single** token (`TokenKind::EqEq`, not two `Eq`).

### 3.9 Attributes — ast.rs:3452-3704, `rustc_ast/src/attr/mod.rs`

```rust
pub struct Attribute { pub kind: AttrKind, pub id: AttrId, pub style: AttrStyle /* Outer|Inner */, pub span: Span }
// ids must come from sess.psess.attr_id_generator
rustc_ast::attr::mk_attr_word(g, AttrStyle::Outer, sym::inline, sp)                            // #[inline]          (attr/mod.rs:632)
rustc_ast::attr::mk_attr_nested_word(g, AttrStyle::Inner, sym::allow, sym::dead_code, sp)     // #![allow(dead_code)] (656)
rustc_ast::attr::mk_attr_name_value_str(g, style, name, val, sp)                              // #[doc = "..."]       (703)
rustc_ast::attr::mk_attr_from_item(g, AttrItem { unsafety: Safety::Default, path, args: AttrArgs::Delimited(DelimArgs{..}), span }, None, style, sp)  // anything, e.g. #[derive(Debug, Clone)] (595)
```

`#[derive(Debug, Clone, Copy)]` built with `mk_attr_from_item` and `tokens: None` works with
the built-in derives (verified).

### 3.10 Worked example: `fn main() { let x = 1 + 2; foo(x); println!("{}", x); }` (verified)

```rust
fn ident(s: &str, sp: Span) -> Ident { Ident::new(Symbol::intern(s), sp) }
fn path(segs: &[&str], sp: Span) -> Path {
    Path { span: sp, segments: segs.iter().map(|s| PathSegment::from_ident(ident(s, sp))).collect() }
}
fn expr(kind: ExprKind, span: Span) -> Box<Expr> {
    Box::new(Expr { id: DUMMY_NODE_ID, kind, span, attrs: AttrVec::new(), tokens: None })
}
fn int_lit(v: &str, sp: Span) -> Box<Expr> {
    expr(ExprKind::Lit(token::Lit::new(token::LitKind::Integer, Symbol::intern(v), None)), sp)
}
fn pat_ident(name: &str, sp: Span) -> Box<Pat> {
    Box::new(Pat { id: DUMMY_NODE_ID, kind: PatKind::Ident(BindingMode::NONE, ident(name, sp), None), span: sp })
}
fn block(stmts: ThinVec<Stmt>, span: Span) -> Box<Block> {
    Box::new(Block { stmts, id: DUMMY_NODE_ID, rules: BlockCheckMode::Default, span })
}
fn fn_item(name: &str, name_sp: Span, inputs: ThinVec<Param>, body: Box<Block>, sp: Span) -> Box<Item> {
    let sig = FnSig {
        header: FnHeader { constness: Const::No, coroutine_marker: None, safety: Safety::Default, ext: Extern::None },
        decl: Box::new(FnDecl { inputs, output: FnRetTy::Default(body.span.shrink_to_lo()) }),
        span: sp,
    };
    let generics = Generics {
        params: ThinVec::new(),
        where_clause: WhereClause { has_where_token: false, predicates: ThinVec::new(), span: name_sp.shrink_to_hi() },
        span: name_sp.shrink_to_hi(),
    };
    Box::new(Item {
        attrs: AttrVec::new(), id: DUMMY_NODE_ID, span: sp,
        vis: Visibility { kind: VisibilityKind::Inherited, span: sp.shrink_to_lo() },
        kind: ItemKind::Fn(Box::new(Fn {
            defaultness: Defaultness::Implicit, ident: ident(name, name_sp), generics, sig,
            contract: None, define_opaque: None, body: Some(body), eii_impl: None,
        })),
        tokens: None,
    })
}

// let x = 1 + 2;
let local = Local {
    id: DUMMY_NODE_ID, super_: None, pat: pat_ident("x", x_sp), ty: None,
    kind: LocalKind::Init(expr(ExprKind::Binary(respan(plus_sp, BinOpKind::Add), int_lit("1", one_sp), int_lit("2", two_sp)), bin_sp)),
    span: let_sp, colon_sp: None, attrs: AttrVec::new(), tokens: None,
};
// foo(x);
let call = expr(ExprKind::Call(expr(ExprKind::Path(None, path(&["foo"], foo_sp)), foo_sp),
                               thin_vec![expr(ExprKind::Path(None, path(&["x"], x2_sp)), x2_sp)]), call_sp);
// println!("{}", x);   — tokens carry OUR spans with SyntaxContext::root()
let tts = vec![
    TokenTree::token_alone(TokenKind::lit(token::LitKind::Str, Symbol::intern("{}"), None), str_sp),
    TokenTree::token_alone(TokenKind::Comma, str_sp),
    TokenTree::token_alone(TokenKind::Ident(Symbol::intern("x"), IdentKind::Normal), x3_sp),
];
let mac = Box::new(MacCall {
    path: path(&["println"], print_sp),
    args: Box::new(DelimArgs { dspan: DelimSpan::from_pair(lparen_sp, rparen_sp), delim: Delimiter::Parenthesis, tokens: TokenStream::new(tts) }),
});
let body = block(thin_vec![
    Stmt { id: DUMMY_NODE_ID, kind: StmtKind::Let(Box::new(local)), span: let_sp },
    Stmt { id: DUMMY_NODE_ID, kind: StmtKind::Semi(call), span: call_sp },
    Stmt { id: DUMMY_NODE_ID, kind: StmtKind::MacCall(Box::new(MacCallStmt { mac, style: MacStmtStyle::Semicolon, attrs: AttrVec::new(), tokens: None })), span: print_sp },
], body_sp);
let krate = Crate {
    id: DUMMY_NODE_ID, attrs: AttrVec::new(), items: thin_vec![foo_item, fn_item("main", main_sp, ThinVec::new(), body, item_sp)],
    spans: ModSpans { inner_span: whole, inject_use_span: whole.shrink_to_lo() }, is_placeholder: false,
};
```

After expansion, `-Zunpretty`-style output, printed with `pprust` in `after_expansion`:

```rust
extern crate std;
#[prelude_import]
use std::prelude::rust_2024::*;
fn foo(v: i32) {}
fn main() {
    let x = 1 + 2;
    foo(x);
    { ::std::io::_print(format_args!("{0}\n", x)); };
}
```

The kitchen-sink test (§9) also built and ran the following, all with correct output: `use`,
`const`, `#[derive]` struct and enum (unit, tuple and struct variants), a trait with a `&self`
method, a trait impl, an inherent impl with a `Self` return type and shorthand struct literal,
a generic fn with a `T: Clone` bound, `&[T]` and `Option<T>`, a method-call chain,
`Vec::<i32>`, tuple, array, `&a`, `+=`, `-=`, `r[0]`, `t.1`, a `for` over `0..3`, `while`,
`match` with or-patterns, struct patterns, a tuple-struct pattern with a guard, and `_`,
`if let … else if … else`, a closure `|z: i32| z + 1`, `loop { break }`, `as` casts,
`TyKind::Infer` (`(i32, _)`), a `return`, and `println!` with 6 arguments.

---

## 4. Pretty-printing our AST (`--emit-ast-debug`)

`rustc_ast_pretty` is shipped in rustc-dev (`librustc_ast_pretty-*.rmeta` in the sysroot)
and works on our AST (verified):

```rust
extern crate rustc_ast_pretty;
use rustc_ast_pretty::pprust;
pprust::crate_to_string_for_macros(&krate);   // pprust/mod.rs:108
pprust::item_to_string(&item); pprust::expr_to_string(&e); pprust::ty_to_string(&t);
pprust::stmt_to_string(&s); pprust::tts_to_string(&ts);   // pprust/mod.rs:24-69
// full fidelity: pprust::state::print_crate(sm, krate, filename, src, ann, is_expanded, edition, g) (state.rs:239)
format!("{krate:#?}")   // every AST node derives Debug (that is what -Zunpretty=ast-tree prints)
```

A `--emit-ast-debug` flag is straightforward. Strip the flag from `args` before calling
`compiler_entrypoint`, then:
- in `after_crate_root_parsing`, print `pprust::crate_to_string_for_macros(krate)` to show
  the AST as we built it;
- in `after_expansion`, print the expanded crate:
  `let (_, k) = tcx.resolver_for_lowering(); pprust::crate_to_string_for_macros(&k.borrow())`.

**rustc's own `-Zunpretty=…` does not see our AST.** The driver handles `sess.opts.pretty`
right after parsing the stub and returns before `after_crate_root_parsing` (lib.rs:279-294).
`-Zunpretty=expanded` therefore prints the empty stub crate. The HIR and MIR dumps
(`-Zunpretty=hir`, `--emit=mir`, `-Zdump-mir`) are not affected by this when given to a normal
compile. Only `-Zunpretty` short-circuits.

---

## 5. Gotchas

### 5.1 Prelude, `main`, edition

- **Do not add `extern crate std` or the prelude `use` yourself.** `configure_and_expand`
  calls `rustc_builtin_macros::standard_library_imports::inject` (`rustc_interface/src/passes.rs:164`).
  It adds `extern crate std; #[prelude_import] use std::prelude::rust_20xx::*;` with
  def-site hygiene. `#![no_std]` and `#![no_core]` in `Crate.attrs` are honored.
- **Set the edition.** The default is 2015, which uses the `rust_2015` prelude and old path
  rules. Pass `--edition=2024` in `args` (only if the user did not pass one), or set
  `config.opts.edition = Edition::Edition2024` in `config()`. Spans in `SyntaxContext::root()`
  take `sess.edition()`.
- `fn main` at the crate root with no attributes is the entry point. The crate type defaults to
  `bin`, and `--crate-type lib` works. `#![crate_type]`, `#![crate_name]` and `#![feature]` go
  in `Crate.attrs`. They are read from the **replaced** crate, because
  `create_and_enter_global_ctxt` runs `pre_configure_attrs(&krate.attrs)` after our callback
  (passes.rs:979-996).
- `passes::parse` injects `-Zcrate-attr=…` attributes into the **stub** crate (passes.rs:86-91).
  Keep them: `new.attrs.extend(std::mem::take(&mut krate.attrs))`.
- `ast_validation::check_crate` runs **after** expansion (passes.rs:272). Invalid but
  well-formed constructs, such as a free `fn` without a body or `pub` on a trait-impl item,
  become normal errors rather than ICEs. Do not count on it for everything, though; see §5.4.

### 5.2 Hygiene / `SyntaxContext`

- Give every user-derived span `SyntaxContext::root()`. Identifiers in our AST and in our
  `MacCall` token streams then resolve against user bindings exactly as written Rust would
  (`println!("{}", x)` found our `let x`, verified).
- Macro expansion creates its own contexts. Do not add marks yourself.
- **Temporaries our desugaring introduces are not hygienic.** If we generate
  `let tmp = …; println!("{}", tmp)`, `tmp` can clash with a user `tmp`. The simplest fix is to
  generate names Swift cannot spell: a reserved prefix such as `__tsw0`, plus a lint that
  forbids it in rustyswift. Real hygiene would need a fresh `ExpnId`.
  `Span::mark_with_reason(allow_internal_unstable, DesugaringKind, LocalDefId, edition, hcx)`
  (`rustc_span/src/hygiene.rs:1104`) needs a `LocalDefId` and a stable-hash context, and we
  have neither before resolve. Not worth it now.
- `allow_internal_unstable` is attached to expansions. Our root-context spans are subject to
  normal stability checks. Using unstable std internals directly fails with E0658. For example,
  building `ExprKind::FormatArgs` by hand needs the `fmt_internals` feature (verified). The
  workaround is `#![feature(fmt_internals)] #![allow(internal_features)]` in `Crate.attrs`
  (verified working). It is better to emit a `MacCall` (`println!`, `format!`) and let the
  real macro supply the internal-unstable spans.
- **Passing arbitrary expressions to a macro:** a `MacCall` takes *tokens*, and our expressions
  are AST without tokens. Options:
  (a) bind each argument to a reserved temporary with `let`, then pass the identifier token;
  (b) emit `ExprKind::FormatArgs` directly (see `rustc_ast/src/format.rs:44-288`,
  `FormatArguments::new()/add()`), which needs `fmt_internals` as above, and wrap it in
  `::std::io::Write::write_fmt(&mut ::std::io::stdout(), <fa>)`;
  (c) pretty-print the subexpression and re-lex it with `rustc_parse`, which loses our spans,
  so do not.
  (a) is recommended for `print(...)` and string interpolation:
  `"a \(e) b"` becomes `{ let __tsw0 = &(e); format!("a {} b", __tsw0) }`.
- `format_args!` computes spans *inside* the string literal token from the literal's source
  snippet. If the token's span covers Swift text that differs from the Rust literal (for
  example a Swift interpolated string), format-string error spans may land oddly. Point that
  token's span at the whole Swift literal and keep the generated format strings simple.

### 5.3 Attributes

- `Attribute.id` must come from `sess.psess.attr_id_generator.mk_attr_id()`. The `mk_attr_*`
  helpers do this.
- Built-in derives (`Debug`, `Clone`, `Copy`, `PartialEq`, `Hash`, `Default`, …) and built-in
  attributes (`#[inline]`, `#[allow]`, `#[test]`) work on our token-less items.

### 5.4 Things that panic (ICE) on malformed or token-less AST

Each entry below was either verified by running it or read in the source:

| Malformed input | Result |
|---|---|
| `Path { segments: [] }` in an expression | ICE in `rustc_resolve` late diagnostics (verified) |
| `token::Lit { kind: Bool, symbol: "yes" }` | ICE `assert!(symbol.is_bool_lit())` at lowering (verified) |
| `Str`/`Char`/`Byte` literal with an invalid escape | ICE "failed to unescape …" (`literal.rs:84-125`) |
| `ExprKind::Let` outside an `if`/`while` condition or `&&` chain | ICE in THIR match checking (verified, `check_match.rs:427`) |
| `tokens: None` on an item given to a **proc-macro** derive or attribute (serde, tokio, …) | panic `missing tokens for node` (`TokenStream::from_ast`, tokenstream.rs:652; `Annotatable::to_tokens`, `rustc_expand/src/base.rs:119`) |
| `#[cfg]` or `#[cfg_attr]` anywhere inside an item that also has `#[derive]` | same panic: `cfg_eval` calls `to_tokens()` (`rustc_builtin_macros/src/cfg_eval.rs:74-100`) |
| `ExprKind::Err`, `ExprKind::Dummy` or `PatKind::Err` without an error emitted earlier | delayed-bug ICE |
| Non-`DUMMY_NODE_ID` ids | silently accepted in release (only a `debug_assert`), but risk collisions: **do not** |
| Empty identifier `""` or a keyword as an identifier (e.g. `fn`) | **no** ICE; normal resolve error (prints `r#fn`). Swift identifiers that are Rust keywords (`fn`, `match`, `impl`, `type`, `move`, `ref`, `mod`, …) behave as raw identifiers. `self`, `Self`, `super` and `crate` keep their special meaning. |

Fixes for the token-related rows:
- Do not emit `#[cfg]` on derived items.
- When proc macros are needed later, supply `Item.tokens = Some(LazyTokenStream::new_direct(ts))`
  (tokenstream.rs:117) with a token stream we synthesize from our own tokens.

**Fallback for unknown constructs:** emit an error with `dcx().span_err(..)`. That returns an
`ErrorGuaranteed`, which you can then put in an `ExprKind::Err(guar)` node.

### 5.5 Diagnostics will speak Rust

Messages and suggestions use Rust terms. For example, `help: try using a conversion method: x.to_string()`
appears on the Swift source, and `i32` appears in type names. This is acceptable for v1.
Options for later:
- Map Swift names to Rust names that read naturally, e.g. `type Int = i64` in a runtime prelude.
- Install a custom emitter or translate messages (`psess_created` gives `&mut ParseSess`).
- Add `-Z` flags such as `-Zui-testing`/`-Zteach`. These do not remove suggestions.

### 5.6 Cargo / toolchain setup for a `rustc_private` crate (verified)

`rust-toolchain.toml` (already in the repo):

```toml
[toolchain]
channel = "nightly-2026-12-16"          # rustc 1.102.0-nightly (2c3183f9c 2026-12-15)
components = ["rustc-dev", "llvm-tools-preview", "rust-src"]
```

`Cargo.toml`: **no dependencies** for the rustc crates. They come from the sysroot through
`extern crate`.

```toml
[package]
name = "rustyswift"
edition = "2024"

[package.metadata.rust-analyzer]
rustc_private = true        # lets rust-analyzer resolve rustc_* crates

# [profile.release] lto must stay off: -Clto fails with "crate `rustc_*` required to be available in rlib format"
# (tests/ui-fulldeps/lto-with-rustc-private.rs)
```

`src/main.rs` header:

```rust
#![feature(rustc_private)]
extern crate rustc_driver;      // REQUIRED: links librustc_driver-*.so; every other rustc_* crate is inside it
extern crate rustc_ast; extern crate rustc_ast_pretty; extern crate rustc_interface;
extern crate rustc_session; extern crate rustc_span; extern crate rustc_errors; extern crate rustc_middle;
extern crate thin_vec;
```

Leaving out `extern crate rustc_driver;` produces "crate `rustc_serialize` required to be
available in rlib format … try adding `extern crate rustc_driver;`"
(`tests/ui-fulldeps/missing-rustc-driver-error.stderr`).

**Dynamic linking.** The binary has `NEEDED librustc_driver-<hash>.so`, which lives in
`$(rustc --print sysroot)/lib`.
- `cargo run` works, because cargo adds that directory to `LD_LIBRARY_PATH`.
- Running `./target/debug/rustyswift` directly fails:
  `error while loading shared libraries: librustc_driver-….so` (verified).
- Fix: add this `build.rs` (verified; it produces `RUNPATH [/root/.rustup/toolchains/nightly-2026-12-16-…/lib]`):

```rust
fn main() {
    let out = std::process::Command::new(std::env::var("RUSTC").unwrap())
        .args(["--print", "sysroot"]).output().unwrap();
    let sysroot = String::from_utf8(out.stdout).unwrap();
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}/lib", sysroot.trim());
}
```

**Sysroot.** The driver finds the sysroot (std rlibs, linker settings) from the location of
the loaded `librustc_driver.so` (`rustc_session/src/filesearch.rs:265-280`, `current_dll_path`).
Through the rpath that is the toolchain, so `std` links with no `--sysroot` flag (verified).
If the binary is relocated or distributed, ship it next to that toolchain or pass `--sysroot`.

**Runtime crates** such as a `rustyswift_rt` support library must be compiled by the *same*
rustc. Pass them with `--extern rustyswift_rt=path/librustyswift_rt.rlib -L dependency=…`, just as for
any rustc invocation.

---

## 6. Feasibility notes: HIR-level hooking and name-resolution hooks

**Hooking at HIR instead of AST: possible in principle, not practical.**
- HIR is produced per owner by the `lower_to_hir(LocalDefId)` query
  (`rustc_middle/src/queries.rs:236`, provider at `rustc_ast_lowering/src/lib.rs:102-105`).
- Its input is `index_ast`, which steals the resolved AST and the `ResolverAstLowering`
  (`queries.rs:198-218`).
- The `LocalDefId`s, def paths, import resolutions and partial resolutions all come from
  `rustc_resolve` running on an *AST*.
- Emitting HIR directly would mean reimplementing def collection, name resolution and the
  `ResolverAstLowering` outputs, and producing arena-allocated HIR with `HirId`s.
- `override_queries` can replace `lower_to_hir` or `typeck` for selected owners, but only
  after an AST has created those owners.
- Conclusion: **AST is the right integration level.** AST also gives us macros (`println!`,
  `vec!`, derives) for free.

**Name-resolution hooks for mapping Swift methods (`append` → `push`): there are none.**
- `rustc_resolve` has no plugin hooks. Method names are not resolved in resolve anyway; they
  are resolved during type checking by method probing (`rustc_hir_typeck::method::probe`). No
  callback can rename a method there.
- We could override the `typeck` provider, but that means forking typeck.
- Workable approaches, best first:
  1. **Extension traits in a runtime crate.** For example
     `pub trait SwiftArray<T> { fn append(&mut self, x: T); var count … }` with
     `impl<T> SwiftArray<T> for Vec<T> { fn append(&mut self, x: T) { self.push(x) } }`,
     and a `use rustyswift_rt::prelude::*;` item injected at the top of every module, or a
     `#[prelude_import]`-style glob. Typeck then finds `append` naturally. Diagnostics say
     `append`, user-defined `append` methods still win (inherent methods come before trait
     methods), and it works on generics. Recommended.
  2. Syntactic renaming in our lowering, e.g. `x.append(y)` → `x.push(y)`. This works without
     type information but breaks user types that define `append`. Only use it for
     free-function or global-name mapping (`print` → `println!`, `Int` → `i64`), where it is
     unambiguous.
  3. A type-directed rewrite would need types. The only realistic way is a second compile
     pass: run to `after_analysis`, query `tcx.typeck(..)`, then regenerate the AST and
     recompile. That is slow and complex; avoid it.
- `after_expansion` and `after_analysis` remain useful read-only hooks, for example for
  Swift-specific lints over HIR (`tcx.hir_crate_items(())`, as in
  `tests/ui-fulldeps/obtain-borrowck.rs`). Custom lints can also be registered through
  `Config.register_lints`.

---

## 7. Minimal driver skeleton (compiled and run against this toolchain)

```rust
#![feature(rustc_private)]
extern crate rustc_ast; extern crate rustc_ast_pretty; extern crate rustc_driver;
extern crate rustc_interface; extern crate rustc_middle; extern crate rustc_session; extern crate rustc_span;

use std::path::PathBuf;
use rustc_ast::{AttrVec, Crate, DUMMY_NODE_ID, ModSpans};
use rustc_driver::{Callbacks, Compilation};
use rustc_interface::interface;
use rustc_session::config::Input;
use rustc_span::{BytePos, FileName, Span, SyntaxContext, edition::Edition};

struct RustySwiftCallbacks { path: PathBuf, dump_ast: bool }

impl Callbacks for RustySwiftCallbacks {
    fn config(&mut self, config: &mut interface::Config) {
        config.input = Input::Str { name: FileName::Custom("rustyswift-stub".into()), input: String::new() };
        config.opts.edition = Edition::Edition2024;      // better: inject --edition=2024 into args if absent
        if config.opts.crate_name.is_none() {
            config.opts.crate_name = Some(self.path.file_stem().unwrap().to_str().unwrap().replace('-', "_"));
        }
    }
    fn after_crate_root_parsing(&mut self, compiler: &interface::Compiler, krate: &mut Crate) -> Compilation {
        let sess = &compiler.sess;
        let sf = match sess.source_map().load_file(&self.path) {
            Ok(sf) => sf,
            Err(e) => sess.dcx().fatal(format!("couldn't read {}: {e}", self.path.display())),
        };
        let src = sf.src.clone().unwrap();               // normalized text: lex THIS
        let whole = Span::new(sf.start_pos, sf.start_pos + BytePos(src.len() as u32), SyntaxContext::root(), None);
        let mut items = /* rustyswift lexer+parser+lowering → ThinVec<Box<ast::Item>>, reporting via sess.dcx() */;
        if sess.dcx().has_errors().is_some() { return Compilation::Stop; }
        let attrs: AttrVec = std::mem::take(&mut krate.attrs);   // keep -Zcrate-attr
        *krate = Crate { id: DUMMY_NODE_ID, attrs, items,
                         spans: ModSpans { inner_span: whole, inject_use_span: whole.shrink_to_lo() }, is_placeholder: false };
        if self.dump_ast { eprintln!("{}", rustc_ast_pretty::pprust::crate_to_string_for_macros(krate)); }
        Compilation::Continue
    }
    fn after_expansion<'tcx>(&mut self, _: &interface::Compiler, tcx: rustc_middle::ty::TyCtxt<'tcx>) -> Compilation {
        if self.dump_ast {
            let (_, k) = tcx.resolver_for_lowering();
            eprintln!("{}", rustc_ast_pretty::pprust::crate_to_string_for_macros(&k.borrow()));
        }
        Compilation::Continue
    }
}

fn main() -> std::process::ExitCode {
    let mut args: Vec<String> = std::env::args().collect();
    let dump_ast = if let Some(i) = args.iter().position(|a| a == "--emit-ast-debug") { args.remove(i); true } else { false };
    let path = PathBuf::from(args.iter().skip(1).find(|a| a.ends_with(".swift")).expect("no .swift input"));
    let early = rustc_session::EarlyDiagCtxt::new(rustc_session::output::ErrorOutputType::default()); // NB: moved to `output`
    rustc_driver::init_rustc_env_logger(&early);
    rustc_driver::install_ice_hook("https://github.com/<org>/rustyswift/issues", |_| ());
    let mut cb = RustySwiftCallbacks { path, dump_ast };
    rustc_driver::catch_with_exit_code(|| rustc_driver::compiler_entrypoint(&args, &mut cb))
}
```

Note that `ErrorOutputType` is now at `rustc_session::output::ErrorOutputType`
(`rustc_session/src/output.rs:361`). It is no longer public from `rustc_session::config`.

---

## 8. API renames that bite if you copy from older blog posts or docs

| Old | Now (this nightly) |
|---|---|
| `rustc_driver::RunCompiler::new(..).run()` / `rustc_driver::run_compiler(args, cb)` | `rustc_driver::compiler_entrypoint(&args, &mut cb)` |
| `P<T>`, `rustc_ast::ptr::P` | `Box<T>` |
| `Path.tokens`, `Ty.tokens`, `Pat.tokens`, `Block.tokens`, `Visibility.tokens` | removed |
| `token::IdentIsRaw` | `token::IdentKind::{Normal, Raw, ForcedKeyword}` |
| `FnHeader.coroutine_kind` | `FnHeader.coroutine_marker: Option<CoroutineMarker>` |
| `Item.ident` | inside the kind (`Fn.ident`, `ItemKind::Struct(Ident, ..)`, …) |
| `ItemKind::Impl(Box<Impl>)` with `of_trait: Option<TraitRef>` | `ItemKind::Impl(Impl)` with `of_trait: Option<Box<TraitImplHeader>>` |
| `ItemKind::Mod(Safety, ModKind)` | `ItemKind::Mod(Safety, Ident, ModKind)` |
| `Fn { .. }` without `eii_impl` | has `contract`, `define_opaque`, `eii_impl` |
| `Param` without `has_const_keyword` | has `has_const_keyword: bool` |
| `FieldDef { safety, default, .. }` | `extras: Option<Box<FieldDefExtras>>` |
| `Trait` without `impl_restriction` | has `impl_restriction: ImplRestriction` and `constness` |
| `ConstItem.expr` | `ConstItem.body` |
| `Arm.guard: Option<P<Expr>>` | `Option<Box<Guard { cond: Expr, span_with_leading_if }>>` |
| `ByRef::Yes(Mutability)` | `ByRef::Yes(Pinnedness, Mutability)` |
| `rustc_span::source_map::{Spanned, respan}` | `rustc_span::{Spanned, respan}` |
| `rustc_session::config::ErrorOutputType` | `rustc_session::output::ErrorOutputType` |

---

## 9. Verification artifacts (scratchpad, not in repo)

- `/tmp/claude-0/s/280570444353/scratchpad/drvtest/` is a cargo project pinned to
  `nightly-2026-12-16`, with an rpath `build.rs`.
  - `src/main.rs` is the hello example with real per-token spans into `hello.swift`, plus
    `--emit-ast-debug`. It supports `TSW_TY=String` (type error rendered on the .swift),
    `TSW_ERR=1` (our own diagnostic + `Compilation::Stop`, exit 1) and `TSW_BAD=<case>`
    (malformed-AST experiments from §5.4).
  - `src/bin/sink.rs` is the kitchen-sink AST builder from §3.10. It compiles to a binary
    that prints `14 6 2 P { x: 2, y: 3 } (0, Some(10)) done "ok"`, and also exercises a
    hand-built `ExprKind::FormatArgs`.
- `/tmp/claude-0/s/280570444353/scratchpad/norpath/` demonstrates the missing-rpath failure
  and the session-globals panic outside the compiler thread.
