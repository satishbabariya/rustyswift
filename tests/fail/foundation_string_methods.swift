// error: `trimmingCharacters(in:)` is Foundation and is not available
// error: use `String(s.trim())`
// error: `components(separatedBy:)` is Foundation and is not available
// error: `replacingOccurrences(of:with:)` is Foundation and is not available
// error: `capitalized` is Foundation and is not available
let s = " a,b "
print(s.trimmingCharacters(in: .whitespaces))
print(s.components(separatedBy: ","))
print(s.replacingOccurrences(of: "a", with: "b"))
print(s.capitalized)
