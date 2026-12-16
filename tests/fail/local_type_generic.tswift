// error: type 'Box' cannot be nested in generic function 'f'
func f<T>(_ x: T) -> Int {
    struct Box { let v: Int }
    return Box(v: 1).v
}
