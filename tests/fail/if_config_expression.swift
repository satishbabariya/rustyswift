// `#if` goes around declarations, statements, switch cases and postfix members, not inside an
// expression.
// error: `#if` cannot be used as an expression
#if DEBUG
let x = 1
#endif
let y = #if DEBUG
#endif
