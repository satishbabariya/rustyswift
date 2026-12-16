# #189: no warnings from generated code; unused-value warnings in Swift terms

**Decision.** A program that Swift compiles without warnings compiles without warnings here. The
warnings rustc still gives about the user's own code (unused value, a variable written but never
read) are worded as Swift words them.

**Lowering.**
- A struct-like enum payload pattern whose sub-pattern is a binding of the same name is emitted
  in shorthand (`Case { pc }`, `PatField::is_shorthand`). rustc's `redundant field pattern` lint
  then has nothing to report.
- The compiler's rebinding of pattern bindings (`let x = Unref::new(x).ts_unref();` in arm
  bodies and `if`/`guard` bodies, and the copies in `where` guards) carries
  `#[allow(unused_variables, unused_mut)]`. Such a rebinding is unused when the Swift binding is
  used only by the guard or a later condition.
- The diagnostics emitter rewrites `unused variable: `x`` as
  `value 'x' was never used; consider replacing with '_' or removing it`. It rewrites
  `variable `x` is assigned to, but never used` as
  `variable 'x' was written to, but never read`, and drops rustc's "prefix it with an
  underscore" help.
- `tests/conformance/run.sh` fails a program that compiles with a warning (kind `warnings`)
  unless it contains `// expect-warning`.

**Deviations.** A pattern binding that nothing uses, not even a guard (`case let .pow(a, n)
where n == 0` with `a` unused), gets no warning. The pattern binding itself counts as used by
its rebinding. Swift warns about it.
