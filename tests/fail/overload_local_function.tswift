// Local functions are not overloaded by parameter type (#317): they would share one Rust name.
func outer() -> String {
    func show(_ n: Int) -> String { "n\(n)" }
    func show(_ s: String) -> String { s }
    return show(1) + show("a")
}
print(outer())
// error: overloads of local function `show(_:)` are not supported
