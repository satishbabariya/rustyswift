// error: cannot assign to value: 'limit' is a 'let' constant
// A global `let` that functions use (#220) cannot be assigned, in a function or at the top level.
let limit = Int("10") ?? 0
func check(_ x: Int) -> Bool { x < limit }
func raise() {
    limit = 20
}
print(check(3))
