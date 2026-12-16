// Pattern bindings that nothing reads are reported, at the binding (#202); bindings read only by
// a `where` guard or a later condition are not.
// error: immutable value 'x' was never used; consider replacing with '_' or removing it
// error: value 'a' was never used
// error: value 'z' was never used
// error: value 'w' was never used
// error: value 'q' was never used
// not-error: value 'y'
// not-error: value 'n'
// not-error: value 'v'
// not-error: value 'r'
// not-error: value 'k'
// not-error: value 'b'
enum E { case pow(Int, Int), one(Int) }
func f(_ e: E, _ o: Int?) -> Int {
    if let x = o { print("some") }
    if let y = o, y > 0 { print("pos") }
    switch e {
    case let .pow(a, n) where n == 0: return 1
    case .pow(let b, let m): return b * m
    case .one(let z): return 0
    }
}
func g(_ xs: [E]) {
    for case .one(let w) in borrow xs { print("one") }
    for case .one(let v) in borrow xs where v > 1 { print("big") }
    guard let q = xs.first else { return }
    guard let r = xs.last, case .one(let k) = r, k > 0 else { return }
}
print(f(.pow(2, 3), 1))
g([.one(2)])
print(missing)
