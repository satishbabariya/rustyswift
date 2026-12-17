// The unused-value warning says "immutable value" for `let` and pattern bindings and "variable"
// for `var` bindings, as Swift does (#228).
// error: immutable value 'a' was never used; consider replacing with '_' or removing it
// error: variable 'b' was never used; consider replacing with '_' or removing it
// error: immutable value 'x' was never used
// error: variable 'y' was never used
// error: variable 'z' was never used
// error: immutable value 'w' was never used
// error: cannot find value `missing` in this scope
// not-error: unused variable
func f(_ o: Int?) {
    let a = 1
    var b = 2
    if let x = o {}
    if var y = o {}
    switch o {
    case .some(var z) where o == 1: break
    case .some(let w): break
    case .none: break
    }
}
f(1)
print(missing)
