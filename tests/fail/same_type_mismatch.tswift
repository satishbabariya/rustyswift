// error: mismatched types
func larger<T: Comparable, U>(_ a: T, _ b: U) -> T where T == U {
    return a < b ? b : a
}

print(larger(3, "x"))
