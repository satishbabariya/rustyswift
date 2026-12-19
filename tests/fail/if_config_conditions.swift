// The conditions of `#if`: Swift's messages for a malformed one.
// error: invalid conditional compilation expression
// error: `foo(…)` is not a platform condition
// error: 'os' requires a single unlabeled argument for the operating system
// error: 'compiler' requires a single unlabeled argument for the version comparison (>= or < a version)
// error: 'canImport' requires a module name
// error: expected '&&' or '||' expression
// error: incomplete condition in conditional compilation directive
// error: unexpected 'if' keyword following '#else' conditional compilation directive; did you mean '#elseif'?
// error: unary operator cannot be separated from its operand
// not-error: aborting due to 1 previous
#if foo(bar)
#endif
#if 1 + 2
#endif
#if os(macOS, iOS)
#endif
#if compiler(6.0)
#endif
#if canImport()
#endif
#if DEBUG == true
#endif
#if
#endif
#if FIRST
#else if SECOND
#endif
#if ! DEBUG
#endif
print("after")
