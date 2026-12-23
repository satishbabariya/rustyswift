protocol Event { var p: Int { get } }
struct A: Event { let p: Int }
func identity<T>(_ x: T) -> T { x }
let events: [any Event] = [A(p: 2)]
let value = (events, 1.5)
print(identity(value).1 + 1, identity(value).0.count)
