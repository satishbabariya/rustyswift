// a value of a generic type in an `Any` prints as its value
struct Box<T> { var v: T; func any() -> Any { v } }
print(Box(v: "a").any())
func f<T>(_ x: T) -> Any { x }
print(f(3))
struct Pair<A, B> { var a: A; var b: B }
func pack<T>(_ xs: [T]) -> [Any] { var out: [Any] = []; for x in xs { out.append(x) }; return out }
print(pack([Pair(a: 1, b: "x")])[0], pack([1.5, 2.5]))
