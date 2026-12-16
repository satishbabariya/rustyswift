/* a block comment /* nested */ still a comment */
import Foundation

@rust(derive(Debug))
public struct Point {
    var x: Int = 0x1F
    mutating func moved(by d: Int) -> Point { return Point(x: x + d) }
}

actor Counter {
    var value: Int { get { 1_000 } }
}

func show(_ p: Point) async throws -> String {
    let name = "x is \(p.x + (1 * 2)) and \(f(g(1)))"
    let raw = #"no \(interpolation)"#
    let c: Character = 'a'
    let more = """
        lines \(name)
        """
    let n = 3.25e2
    if p is Point, let q = p as? Point { _ = copy q }
    // done
    return name + raw + more + String(n) + String(c)
}
