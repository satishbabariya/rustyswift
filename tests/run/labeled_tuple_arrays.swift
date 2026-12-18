// An array (or optional) of labeled tuples prints its labels, as in Swift.
let scores = ["bo": 2, "ana": 3]
print(scores.sorted { $0.key < $1.key })
let pairs: [(name: String, age: Int)] = [("Ann", 31), ("Bo", 25)]
print(pairs)
let found: (name: String, age: Int)? = pairs.first
print(found)
let none: (x: Int, y: Int)? = nil
print(none)
