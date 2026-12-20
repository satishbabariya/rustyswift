// Two top-level `let`s of one name: Swift's "invalid redeclaration", not two generated statics
// (`__g_cs`) defined twice.
// error: invalid redeclaration of `cs`
// error: `cs` previously declared here
// not-error: __g_
// not-error: defined multiple times
let cs: [Character] = ["a", "b"]
let cs: [Character] = ["c"]
print(cs)
