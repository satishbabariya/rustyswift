// generic_recursive.swift with every line that has a syntax error removed, so the rest reaches the lowering
func grow<T>(_ x: T, _ n: Int) -> Int { n == 0 ? 0 : grow([x], n - 1) }
print(grow(1, 3))
