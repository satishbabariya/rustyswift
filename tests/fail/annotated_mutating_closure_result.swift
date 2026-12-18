// error: mismatched types
func demo() {
    var counter = 0
    let f: () -> Int = { counter += 1; return "bad" }
    print(f())
}
demo()
