struct Point: Hashable { var x: Int, y: Int
  static func + (a: Point, b: Point) -> Point { Point(x: a.x + b.x, y: a.y + b.y) }
  static let dirs = [Point(x: 0, y: 1), Point(x: 1, y: 0), Point(x: 0, y: -1), Point(x: -1, y: 0)] }
struct Life { var alive: Set<Point>
  func neighbors(_ p: Point) -> Int { var n = 0; for dx in -1...1 { for dy in -1...1 where dx != 0 || dy != 0 { if alive.contains(Point(x: p.x + dx, y: p.y + dy)) { n += 1 } } }; return n }
  func step() -> Life { var cand = Set<Point>(); for p in alive { for dx in -1...1 { for dy in -1...1 { cand.insert(Point(x: p.x + dx, y: p.y + dy)) } } }
    return Life(alive: Set(cand.filter { let n = neighbors($0); return n == 3 || (n == 2 && alive.contains($0)) })) }
  func render(_ w: Int, _ h: Int) -> String { (0..<h).map { y in String((0..<w).map { alive.contains(Point(x: $0, y: y)) ? "#" : "." }) }.joined(separator: "\n") } }
var life = Life(alive: [Point(x: 1, y: 0), Point(x: 1, y: 1), Point(x: 1, y: 2)])
print(life.render(3, 3)); life = life.step(); print(life.render(3, 3)); print(life.step().alive == Life(alive: [Point(x: 1, y: 0), Point(x: 1, y: 1), Point(x: 1, y: 2)]).alive)
var pos = Point(x: 0, y: 0); var visited: Set<Point> = [pos]
for (i, c) in "RRULLD".enumerated() { let d: Point; switch c { case "U": d = Point.dirs[0]; case "R": d = Point.dirs[1]; case "D": d = Point.dirs[2]; default: d = Point.dirs[3] }; pos = pos + d; if !visited.insert(pos).inserted { print("revisit at", i) } }
print(pos, visited.count)
