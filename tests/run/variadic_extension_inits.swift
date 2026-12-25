struct Box<T> { var items: [T] }
extension Box { init(one: T) { items = [one] } }
extension Box { init(many es: T...) { items = es } }
print(Box(one: 5).items)
print(Box<Int>(many: 1, 2).items)
print(Box(many: 1, 2).items)
struct B { var items: [Int] }
extension B { init(many es: Int...) { items = es } }
print(B(many: 1, 2).items, B(items: [3]).items)
