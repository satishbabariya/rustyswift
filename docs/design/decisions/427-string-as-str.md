# #427: a `String` stands in for `&str` in Rust calls

**Decision.** A `String` (a variable, a call result, an interpolation) passed unlabeled to a Rust
method or function that takes a `&str`, a `&String` or a `Pattern` is lent to it: `s.split(sep)`,
`s.replace(from, to)`, `out.push_str(name)`, `map.get(key)` and `serde_json.from_str(json)` need
no `borrow`. This completes the design in the comment on #427 (gap 3 of
[rust-std-library.md](../proposals/rust-std-library.md)); string literals were done first
([427-str-pattern-literals.md](427-str-pattern-literals.md)).

**How.**
1. *Known pattern methods, at lowering.* A `String`-typed argument of a `STR_PATTERN_METHODS` call
   (`split`, `find`, `replace`, `starts_with`, …, `lower/expr.rs`) lowers to `&x`, with the same
   rules as literals (unlabeled, no program method of that name on `String`).
2. *Everything else, from rustc.* The lowering records each other `String`-typed unlabeled
   argument of a Rust call (`Lcx::borrow_candidates`) unchanged: a method, a static method
   (`Path.new(dir)`), or a crate function called by its path (`std.path.Path.new(dir)`, which
   takes `&S` with `S: AsRef<OsStr>`; `Lcx::crate_fn_args`). While the driver may still
   retry, the emitter holds back all diagnostics and looks for rustc's own fix for a candidate:
   an `E0308`/`E0277` whose suggestion inserts `&` right before it
   (`diagnostics::borrow_probe`). If there is one, the held diagnostics are dropped, and the
   crate is lowered and checked again with those arguments borrowed (`Lcx::borrow_args`; a
   literal becomes a `&str`). At most `MAX_BORROW_ROUNDS` (3) compilations; the last one's
   diagnostics are shown as they are. A program that type-checks costs nothing extra.

3. *Temporaries that must outlive the statement.* A lent temporary (an interpolation or a call
   result, `csv.split("\(sep)")`, or the `String` receiver of a Rust method, `"  x ".trim()`)
   is dropped at the end of the statement, so keeping the result in a `let` or `var` and using
   it later failed with `E0716`. The lowering records each one made inside a statement
   (`Lcx::lent_temps`); on an `E0716` at one of them, the next lowering stores it in a hidden
   variable declared before the statement and set where the temporary was evaluated
   (`let __lent1; let it = csv.split({ __lent1 = …; &__lent1 });`, `Lcx::hoist_args`), as a Rust
   programmer would bind it first. The evaluation order is unchanged. This shares the rounds
   above; `E0716` comes from the borrow checker, so it is only seen once the program type-checks.
   Not inside a closure's single expression or a global's initializer, where the error stays.

**Why not always borrow.** The lowering cannot see a Rust callee's parameter types, and many
take a `String` by value (`names.push(name)`, `map.insert(k, v)`), so only rustc's answer is
exact. A borrow never changes what the program means (the callee only reads), so taking
rustc's suggestion is safe.

**Limits.** ~~Only `String`s~~: other values (`&Path`, `&[u8]`, a struct for
`serde_json.to_string(p)`) are lent the same way since
[427-lent-values.md](427-lent-values.md). `trim_matches` needs a pattern it can search from both ends, which a
`&String` is not; its error now says to pass a one-character literal, a `Unicode.Scalar` or a
predicate, or to use `trim_start_matches`/`trim_end_matches`.
