// Members resolve against the receiver's type when it is known (issue #2).

// a stored `count` on a struct does not hijack `Array.count`
struct Counter { var count: Int }
let c = Counter(count: 3)
let xs = [1, 2, 3]
print(xs.count + c.count)

// a stored `name` on one struct and a computed `name` on another
struct Person { let name: String }
str