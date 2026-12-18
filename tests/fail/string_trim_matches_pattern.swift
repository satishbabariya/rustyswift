// `trim_matches` with a `String` pattern: the `String` is lent, but Rust trims both ends only
// with a pattern it can search from either end; the error says what to pass instead (#427)
let sep = "-"
print("--x--".trim_matches(sep))
// error: `trim_matches` cannot trim a string pattern from both ends
// error: pass a one-character literal
// not-error: DoubleEndedSearcher
// not-error: StrSearcher
