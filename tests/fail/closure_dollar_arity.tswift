// A closure that uses more `$n` than its function type has parameters (#317).
let fs: [(Int) -> Int] = [{ $0 * 2 }, { $1 - 1 }]
print(fs.count)
// error: contextual closure type expects 1 argument, but the closure uses 2 arguments
// not-error: closure@
