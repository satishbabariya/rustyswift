class Key {}
func outer<U>(_ value: U) -> Int {
    func size<Key: Hashable>(_ xs: Set<Key>) -> Int { xs.count }
    func mk() -> some Equatable { 3 }
    return size([1, 2]) + (mk() == mk() ? 1 : 0)
}
print(outer(0))

func plain() -> Int {
    func size(_ xs: Set<Int>) -> Int { xs.count }
    func d(_ m: [String: Int]) -> Int { m.count }
    return size([1, 2]) + d(["a": 1])
}
print(plain())

func dedupe(_ xs: [Int]) -> Int {
    func count<T: Hashable>(_ s: Set<T>, _ m: [T: Int]) -> Int { s.count + m.count }
    return count([1, 1, 2], [3: 1]) + xs.count
}
print(dedupe([5]))
func outer() -> Int {
    func count<T>(_ xs: [T]) -> Int { xs.count }
    return count([1, 2.5])
}
func scoped() -> Int {
    func count(_ xs: [Int]) -> Int { xs.count }
    do {
        func count(_ xs: Set<Int>) -> Int { xs.count }
        print(count([1, 1, 2]))
    }
    return count([1, 2, 2])
}
print(outer(), scoped())
