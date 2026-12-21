protocol Shape { var n: Int { get } }
extension Shape {
    func pick(_ x: Any) -> Self? { x as? Self }
    func isMe(_ x: any Shape) -> Bool { x is Self }
}
struct Sq: Shape { let n: Int }
enum Kind: Shape { case one; var n: Int { 1 } }
let sq = Sq(n: 2)
print(sq.pick(Sq(n: 3))?.n ?? -1, sq.pick(Kind.one)?.n ?? -1, Kind.one.pick(Kind.one)?.n ?? -1, sq.isMe(Kind.one), Kind.one.isMe(Kind.one))
let xs: [any Shape] = [sq, Kind.one]
print(xs.map { sq.isMe($0) })
