// `any Hashable`, `any Equatable`, `any Comparable`
let x: any Hashable = 1
print(x)
let y: [any Equatable] = [1, "a"]
print(y.count, y[1])
let z: any Comparable = 2.5
print("z = \(z)", (x as? Int) ?? 0, x is String)
let a: Any = z
print(a)
