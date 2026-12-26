struct S { var area: Double }
let xs = [S(area: 1), S(area: 7)]
print(xs.map(\.area).reduce(0, +))
print(xs.lazy.map { $0.area }.reduce(0, +))
print(xs.lazy.map(\.area).filter { $0 > 5 }.reduce(0, +))
