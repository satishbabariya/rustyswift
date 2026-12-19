// error: `@_arrayLike` is only for the standard library
@_arrayLike extension Sequence where Element: Equatable {
    func holds(_ x: Element) -> Bool { contains(x) }
}
print([1, 2].holds(2))
