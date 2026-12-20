// error: dynamic cast from 'Any' to 'any Container' is not supported in rustyswift
// error: protocol 'Container' has associated types
// error: dynamic cast from 'Any' to 'CustomStringConvertible' is not supported in rustyswift
// not-error: dynamic casts (`as?`, `as!`, `is`) are not supported
protocol Container { associatedtype Item; var items: [Item] { get } }
struct Bag: Container { var items: [Int] }
let x: Any = Bag(items: [1])
if let c = x as? any Container { print(c) }
if let d = x as? CustomStringConvertible { print(d.description) }
print(x is Container)
