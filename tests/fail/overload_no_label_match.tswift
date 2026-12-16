// A call whose labels or argument count no overload takes lists the overloads (#317), instead
// of "cannot find function".
func f(_ x: Int) -> Int { x }
func f(_ x: String) -> Int { 0 }
print(f(1, 2))
// error: no exact matches in call to `f(_:_:)`
// error: found candidate with parameter types (Int)
// not-error: cannot find function
