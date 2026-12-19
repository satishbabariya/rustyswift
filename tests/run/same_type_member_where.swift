// A member's own `where` on the enclosing type's parameters: the member is implemented for
// `Pair<First, First>` only, as an `extension Pair where First == Second` member is.
struct Pair<First, Second> {
    var first: First
    var second: Second

    func both() -> [First] where First == Second {
        return [copy first, copy second]
    }
}

print(Pair(first: 1, second: 2).both())
