// A declaration in an inactive branch does not exist.
// error: cannot find function `onlyWhenSet` in this scope
#if NOT_SET
func onlyWhenSet() -> Int { 1 }
#endif
print(onlyWhenSet())
