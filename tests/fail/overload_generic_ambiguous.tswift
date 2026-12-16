// Two generic overloads that both take the argument: the call is ambiguous (#301).
protocol Named { var name: String { get } }
protocol Sized { var size: Int { get } }
struct Box: Named, Sized { var name = "box"; var size = 3 }
func show<T: Named>(_ x: T) -> String { x.name }
func show<T: Sized>(_ x: T) -> String { "\(x.size)" }
print(show(Box()))
// error: ambiguous use of `show(_:)`
