func outer() -> String {
    struct Point { var x: Int }
    func show(_ p: Point) -> String { "p\(p.x)" }
    func show(_ n: Int) -> String { "n\(n)" }
    return show(Point(x: 1)) + show(2)
}
print(outer())
