// error: `lazy` may only be used on `var`
func f() {
    lazy func g() {}
    g()
}
f()
