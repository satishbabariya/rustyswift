// A top-level constant used by statements before its declaration: Swift accepts it (the
// program reads the global's storage), so this compiles too.
func describe() -> String { "limit is \(limit)" }
if limit >= 0 { print("checked") }
let limit = 5
print(describe())
