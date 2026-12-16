# "immutable value" versus "variable" in the unused-value warning (#228)

rustc's `unused variable: `x`` lint does not say whether the binding was a `let` or a `var`. The
diagnostics layer reads the source just before the binding's span instead. If the preceding word is
`var` (`var b = 2`, `if var y`, `case .some(var z)`), the warning is Swift's "variable 'b' was
never used; consider replacing with '_' or removing it". Otherwise it is "immutable value 'x' was
never used; consider replacing with '_' or removing it".

**Deviations.** A binding inside a `var` tuple pattern (`var (p, q) = t`) is not preceded by the
word `var`, so it is called an "immutable value". Swift says "initialization of immutable value 'x'
was never used; consider replacing with assignment to '_' or removing it" for a `let` declaration
with an initializer. tswift uses the shorter pattern-binding wording for all bindings.
