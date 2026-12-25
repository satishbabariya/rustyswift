func outer() -> Int {
    func count(_ xs: borrowing [Int]) -> Int { xs.count }
    func cs(_ xs: borrowing Set<Int>) -> Int { xs.count }
    return count([1, 2]) + cs([3, 3])
}
print(outer())
func outer2() -> Int {
    func count(_ xs: borrowing [Int]) -> Int { xs.count }
    let a = [1, 2]
    return count(a) + count([1])
}
print(outer2())
func top(_ xs: borrowing [Int]) -> Int { xs.count }
print(top([1, 2]))
