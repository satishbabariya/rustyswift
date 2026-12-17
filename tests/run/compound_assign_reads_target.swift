// A compound assignment whose right side reads the target (#335): Swift reads the right side
// before the inout access to the target begins.
var ws = ["x", "y"]
ws[0] += ws[1]
ws[1] += ws[0]
var s = "ab"
s += s
var grid = [[1], [2, 3]]
grid[0] += grid[1]
var ns = [1, 2]
ns[0] += ns[1]
print(ws, s, grid, ns)

struct Tags {
    var name = "p"
    var tags = ["a"]
    var parts = ["p", "q"]
    mutating func dup() {
        name += name
        tags += tags
        parts[0] += parts[1]
        self.parts[1] += self.parts[0]
    }
}
var t = Tags()
t.dup()
print(t.name, t.tags, t.parts)

class Box {
    var items = ["a", "b"]
    var n = [1, 2]
}
let b = Box()
b.items[0] += b.items[1]
b.n[0] += b.n[1]
var g = ["g", "h"]
func touch() { g[1] += g[0] }
touch()
func both(_ xs: inout [String]) { xs[0] += xs[1] }
var v = ["v", "w"]
both(&v)
print(b.items, b.n, g, v)

var d = ["a": "1", "b": "2"]
d["a"]! += d["b"]!
d["c", default: ""] += d["a"] ?? ""
var m: [String: [Int]] = ["x": [1], "y": [2]]
m["x"]! += m["y"]!
print(d["a"]!, d["c"]!, m["x"]!)

// the target's index is still evaluated before the right side
var log: [String] = []
func at(_ i: Int) -> Int { log.append("index"); return i }
func val(_ t: String) -> String { log.append("value"); return t }
ws[at(1)] += val(ws[0])
print(ws, log)
