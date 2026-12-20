// Two `let`s of one name in one scope: Swift's "invalid redeclaration" (Rust would let the
// second shadow the first); one in an inner scope shadows, as in Swift.
// error: invalid redeclaration of `v`
// error: `v` previously declared here
// not-error: invalid redeclaration of `w`
func code(_ ch: Character) -> UInt8 {
    let v = ch.asciiValue! - 97
    let v = ch.asciiValue! - 96
    return v
}
func shadow(_ n: Int) -> Int {
    let w = n
    do { let w = w + 1; return w }
}
print(code("c"), shadow(1))
