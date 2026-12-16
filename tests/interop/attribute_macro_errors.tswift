// Errors reported by rustc for attributes: an attribute macro's `compile_error!`, and an
// attribute that does not exist.
import derive_hello

// error: traced: a function may not be called `forbidden`
@traced
func forbidden() {}

// error: cannot find attribute `no_such_attribute` in this scope
@no_such_attribute
func f() {}
