// `hashValue` on any Hashable value: equal values hash equal
struct Point: Hashable { var x: Int; var y: Int }
let a = Point(x: 1, y: 2), b = Point(x: 1, y: 2)
print(a.hashValue == b.hashValue)
print(42.hashValue == 42.hashValue, "swift".hashValue == "swift".hashValue)
let h: Int = [1, 2, 3].hashValue
print(h == [1, 2, 3].hashValue)
