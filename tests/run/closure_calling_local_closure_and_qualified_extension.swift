func f() {
    var n = 0
    var other = 0
    let helper = { other += 1 }
    let inc = { n += 1; helper() }
    inc()
    print(n)
    helper()
    print(other)
}
f()
extension Swift.Array { subscript(at i: Int) -> Element? { i < count ? self[i] : nil } }
extension Collection { subscript(safe i: Index) -> Element? { indices.contains(i) ? self[i] : nil } }
struct Box { subscript(safe i: Int) -> Int { i * 2 } }
print([1, 2][at: 1] ?? 0, [1, 2][at: 5] ?? 0, Box()[safe: 4])
