// An inactive branch is not type-checked, but it must parse (as in Swift).
// error: expected expression
// not-error: cannot find
#if NOT_SET
let x = (1 +
#endif
print("after")
