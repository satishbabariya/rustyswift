// No overload fits the argument types (#266).
func describe(_ x: Int) -> String { "int" }
func describe(_ x: String) -> String { "string" }
print(describe(true))
// error: no exact matches in call to `describe(_:)`
// error: found candidate with parameter types (Int)
