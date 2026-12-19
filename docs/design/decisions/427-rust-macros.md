# #427: Rust macros from RustySwift: `#vec(1, 2, 3)`, `#writeln(out, "{}", x)`

**Decision.** A Rust macro is called with Swift's freestanding-macro syntax: `#` directly followed
by the macro's name, then its arguments in parentheses. `#name(args)` names a macro in scope
(std's prelude macros, or one brought in by an `import`); `#path.name(args)` names one by its path,
as a Rust path does (`#std.vec(1, 2)`, `#serde_json.json(point)`). It lowers to a
`rustc_ast::MacCall` (`ExprKind::MacCall`, or `StmtKind::MacCall` for a macro that is a whole
statement), so rustc resolves and expands the macro itself. This is gap 6 of
[rust-std-library.md](../proposals/rust-std-library.md) and step 6 of its plan.

```swift
import std.fmt.Write

var out = String()
_ = #writeln(&out, "{} + {} = {}", 1, 2, 1 + 2)
let v = #vec(10, 20, 30)
#assert_eq(v.count, 3)
print(#matches(v.first, case .some(10)), out, terminator: "")
```

Swift's own spelling is the reason: `#name(…)` is how Swift calls a freestanding macro
(`#stringify(x)`, `#warning("…")`), and `!` already means force-unwrap and logical not. Rust's
expression and statement macros are what can be called; an item macro (`#macro_rules`,
`#thread_local`) is not, since a macro's arguments are Swift expressions.

**Arguments.** Each argument is a Swift expression, typed and lowered as Swift lowers it
(`v.count`, `s.uppercased()`, closures, string interpolation), and handed to the macro as the
tokens of the Rust expression it lowered to. The macro sees a comma-separated list:

- A string literal without interpolation is a Rust string literal, as written: format strings
  (`"{:>8}"`, `"{x}"`), `#env("HOME")`, `#concat("a", "b")`, `#include_str("data.txt")`. A string
  argument is therefore a `&str` (`#vec("a", "b")` is a vector of `&str`).
- Other literals keep Swift's default types: `#vec(1, 2, 3)` is a vector of `Int` (`i64`), like
  `[1, 2, 3]`.
- A labeled argument is Rust's named argument: `#format("{a}-{b}", a: x, b: y)` is
  `format!("{a}-{b}", a = x, b = y)`.
- A place (a variable, a property, `&x`) is passed as the place, not a copy: the macro decides
  whether it borrows it (`#assert_eq(s, "x")`, `#write(out, …)`) or moves it (`#vec(s)`), under
  Rust's rules. `copy s` passes a copy. `&out` is a mutable borrow, as for an `inout` argument.
- `case <pattern>` is a Swift pattern, matched against the type of the argument before it, for
  macros that take a pattern: `#matches(x, case .some(1...9))`, `#matches(word, case "hello")`. A
  pattern that needs a guard (a `String` literal) gets one, `pattern if guard`; the argument
  before it is lowered as a `switch` subject.

**How the tokens are made.** The lowering cannot write tokens for a lowered expression directly:
rustc's `Nonterminal` (an AST node inside a token stream) is gone, and a macro's input is a
`TokenStream`. So the lowering emits a placeholder call, `__rustyswift_macro(path, args…)`, with
each argument a lowered `rustc_ast::Expr` (`Assign` for a labeled one, `Let` for a pattern). The
module passes that run after the lowering (library path qualification, per-file modules) see the
arguments as ordinary expressions. Then `tokens::fill` (`tokens.rs`), which already gives derive
and attribute macros their input this way, replaces each placeholder, innermost first, by a
`MacCall`: every argument is printed, lexed and re-parsed, and each token takes the span of the
lowered node it came from, so an error rustc reports inside the macro's input (a format string's
missing argument, a type mismatch in `assert_eq!`) points at the RustySwift argument. A
`#name(…)` statement becomes a `StmtKind::MacCall`.

**Name resolution** is Rust's, at the call: a bare name is a macro in the textual or prelude scope
(std's `vec`, `format`, `write`, `writeln`, `print`, `println`, `eprintln`, `assert`,
`assert_eq`, `assert_ne`, `debug_assert*`, `matches`, `panic`, `todo`, `unimplemented`,
`unreachable`, `env`, `option_env`, `concat`, `stringify`, `include_str`, `include_bytes`,
`dbg`, …) or one an `import` brings in (`import serde_json.json` then `#json(…)`); a path names a
`#[macro_export]` macro of a crate, `#serde_json.json(…)`, with no `#[macro_use]`.
`#std.line()` reaches Rust's `line!` where Swift's `#line` would be meant otherwise.

**Swift's own `#` forms keep their meaning.** A bare name that Swift reserves is not a Rust macro:

| Form | Meaning |
|------|---------|
| `#line`, `#column` | the line and column of the `#`, an `Int` |
| `#file`, `#filePath` | the source file's path as it was given to the compiler |
| `#fileID` | `Module/file.swift` |
| `#function` | the enclosing declaration's name, as Swift spells it (`greet(name:)`, `init(x:)`, a property's name; the module's name at top level) |
| `#warning("…")`, `#error("…")` | a compile-time warning or error with that message |
| `#if`, `#elseif`, `#else`, `#endif` | an error: conditional compilation is not supported (`@cfg(…)` on a declaration is Rust's) |
| `#available`, `#unavailable` | an error: there are no Apple platform versions |
| `#selector`, `#keyPath` | an error: Objective-C (a key path is `\Type.property`) |
| `#colorLiteral`, `#imageLiteral`, `#fileLiteral`, `#Preview`, `#externalMacro`, `#dsohandle`, `#isolation`, `#sourceLocation`, `#expect`, `#require` | an error: not available |

**Diagnostics.** `#name` without parentheses (not a Swift form) is "a Rust macro is called with
parentheses"; a space after `#` is an error. A macro rustc cannot find reads "cannot find Rust
macro `#name` in this scope". Errors inside the macro's input are rustc's, spanned in the
argument. An item macro used as a statement is rustc's error.

**Limits.** Only comma-separated expressions can be written, so Rust-only input syntax is out of
reach: `vec![x; n]` (Swift's `Array(repeating:count:)`), `json!({"a": 1})` (pass a value that is
`Serialize`). `#stringify(x + 1)` shows the lowered tokens (`x + 1i64`). `write!`'s `fmt::Result`
is Rust's `#[must_use]` value: `_ = #writeln(…)` discards it.

**Deviations from Swift.** Swift's macros are Swift functions run by the compiler (`@freestanding`
declarations with `#externalMacro` implementations); here `#name` calls a Rust macro, and a
RustySwift program cannot declare one. The Swift forms in the table keep their meaning. `#line`
and `#column` are the position of the `#` (Swift's too). Trailing closures are not taken after a
macro's arguments.
