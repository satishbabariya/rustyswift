// An overflow operator passed as a function value (`reduce(0, &+)`) used to panic the
// compiler; it is the runtime's wrapping function (#317).
print([1, 2, Int.max].reduce(0, &+))
func apply(_ f: (Int, Int) -> Int) -> Int { f(3, 4) }
print(apply(&*), apply(&-), apply(+))
