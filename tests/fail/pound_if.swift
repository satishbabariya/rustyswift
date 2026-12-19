// Conditional compilation is not supported; the whole `#if … #endif` is skipped (#427).
// error: conditional compilation (`#if`) is not supported; a declaration can take `@cfg(…)`
// not-error: expected
#if DEBUG
print("debug")
#else
print("release")
#endif
print("after")
