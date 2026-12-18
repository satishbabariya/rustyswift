// error: `lazy` is only supported on a stored property of a struct or class
func f() -> Int {
    lazy var x: Int = 3
    return x
}
print(f())
