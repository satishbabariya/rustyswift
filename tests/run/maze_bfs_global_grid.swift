struct Point: Hashable, Comparable, CustomStringConvertible {
  var x, y: Int
  static func < (a: Point, b: Point) -> Bool { (a.y, a.x) < (b.y, b.x) }
  static func + (a: Point, b: Point) -> Point { Point(x: a.x + b.x, y: a.y + b.y) }
  var description: String { "(\(x),\(y))" }
  var neighbors: [Point] { [(0,1),(1,0),(0,-1),(-1,0)].map { self + Point(x: $0.0, y: $0.1) } }
}
let maze = ["S.#.....", ".##.###.", "....#...", "##.##.#E"]
let grid = maze.map(Array.init)
func find(_ c: Character) -> Point { for (y, row) in grid.enumerated() { if let x = row.firstIndex(of: c) { return Point(x: x, y: y) } }; fatalError() }
let start = find("S"), end = find("E")
var dist: [Point: Int] = [start: 0], frontier = [start], prev: [Point: Point] = [:]
while !frontier.isEmpty {
  var next: [Point] = []
  for p in frontier.sorted() { for n in p.neighbors where n.y >= 0 && n.y < grid.count && n.x >= 0 && n.x < grid[0].count && grid[n.y][n.x] != "#" && dist[n] == nil { dist[n] = dist[p]! + 1; prev[n] = p; next.append(n) } }
  frontier = next
}
var path = [end]; while let p = prev[path.last!] { path.append(p) }
print(dist[end]!, path.reversed().map(\.description).joined(separator: "->"))
var out = grid; for p in path where out[p.y][p.x] == "." { out[p.y][p.x] = "*" }
print(out.map { String($0) }.joined(separator: "\n"))
print(Set(path).count == path.count, path.min()!, path.max()!)
