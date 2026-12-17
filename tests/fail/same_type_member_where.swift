// error: this same-type requirement is not supported yet
// A member's own `where` on the enclosing type's parameters (an extension works).
struct Pair<First, Second> {
    var first: First
    var second: Second

    func both() -> [First] where First == Second {
        return [copy first, copy second]
    }
}

print(Pair(first: 1, second: 2).both())
