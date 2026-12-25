let xss = [[1, 2], [3]]
print(xss.map { $0.map(String.init).joined() })
print(xss.map { $0.map(String.init) })
let ys = [1, 2]
print(ys.map(String.init))
