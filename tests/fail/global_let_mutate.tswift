// error: cannot use mutating member on immutable value: 'names' is a 'let' constant
// A global `let` that is not a constant is stored like a `var` (#220), but cannot be changed.
func makeNames() -> [String] { ["ann"] }
let names = makeNames()
func add() {
    names.append("bob")
}
print(names.count)
