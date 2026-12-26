@dynamicMemberLookup
struct Bag { var store: [String: Int] = [:]
    subscript(dynamicMember k: String) -> Int { get { store[k, default: 0] } set { store[k] = newValue } } }
struct Grid { var cells = [0, 0, 0]
    subscript(i: Int) -> Int { get { cells[i] } set { cells[i] = newValue } } }
var calls = 0
func next() -> Int { calls += 1; return calls - 1 }
var bags = [Bag(), Bag()]
bags[next()].level += 1
print(calls, bags[0].level)
var g = Grid()
calls = 0
g[next()] &+= 5
print(calls, g.cells)
calls = 0
g[next()] += 2
print(calls, g.cells)
