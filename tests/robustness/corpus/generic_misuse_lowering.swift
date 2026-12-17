// generic_misuse.swift with every line that has a syntax error removed, so the rest reaches the lowering
func id<T>(_ x: T) -> T { x }
let a = id<Int>(1)
func two<T, U>(_ x: T) -> U { x }
let b: String = two(1)
struct W<T> { var v: T }
let w = W<Int, Int>(v: 1)
let w2: W = W(v: 1)
func cmp<T>(_ a: T, _ b: T) -> Bool { a < b }
func eq<T: Equatable>(_ a: T, _ b: T) -> Bool { a == b }
struct NoEq {}
print(eq(NoEq(), NoEq()))
func bad<T: NoSuchProtocol>(_ x: T) {}
func shadow<Int>(_ x: Int) -> Int { x + 1 }
