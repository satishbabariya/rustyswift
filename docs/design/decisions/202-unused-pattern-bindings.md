# Unused pattern bindings are reported (#202)

**Decision.** A pattern binding that nothing reads (`if let x`, `guard let q`, `case .one(let z)`,
`case let .pow(a, n) where n == 0` with `a` unused, `for case .one(let w) in xs`) gets Swift's
unused-value warning, "value 'x' was never used; consider replacing with '_' or removing it", at
the binding's name. A binding that is read only outside the body (by the case's `where` guard, or
by a later condition of the same `if`/`guard`) counts as used, as in Swift.

**Lowering.** Each binding is rebound in the body (`let x = Unref::new(x).ts_unref();`), so the
rebinding is what the body reads, and rustc's `unused_variables` lint fires on it when the body
does not. The rebinding now carries the binding's own span, so the warning points at the name.
#189 allowed `unused_variables` on every rebinding. Now it is allowed only when the binding is
read elsewhere: `Lcx::rebind_in` gives `rebind_stmts` the other parts of the construct (the
`where` clauses of the `switch` case, of a `for case` or a `catch`; the other conditions of an
`if` or `guard`), and the binding counts as read elsewhere when its name occurs there as an
identifier (`dump_mentions` over the `Debug` dump). `unused_mut` stays allowed. The copies made
for a `where` guard (`guard_expr`) keep both allows: the arm's rebinding reports the binding once.

**Deviations.** The check is syntactic: a shorthand `if let x` in another condition, or a name
shadowed inside a later condition's closure, counts as a read. Swift words the warning
"immutable value 'x' was never used"; tswift says "value 'x'", because rustc does not say
whether the binding is a `let` or a `var`.
