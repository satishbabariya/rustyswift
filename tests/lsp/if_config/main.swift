#if DEBUG
func mode() -> String { "debug" }
#else
func mode() -> String { 42 }
#endif
#if NOT_SET
let broken: Int = "not checked"
#endif
let m = mode()
print(m)
