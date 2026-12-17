// Sorting, searching and transforming arrays.
// Ownership: Swift copies here; rustyswift moves, so the program says `copy` (valid Swift 5.9+ on locals).
func run() {
    let nums = [42, 7, 19, 3, 25, 7, 88, 1]
    print(nums.sorted())
    print(nums.sorted { $0 > $1 })
    print(Array(nums.reversed()))
    print(nums.filter { $0 % 2 == 1 })
    print(nums.map { $0 * 10 })
    print(nums.reduce(0) { $0 + $1 })
    print(nums.reduce(1) { $0 * ($1 % 5 + 1) })
    print(nums.allSatisfy { $0 > 0 }, nums.contains { $0 > 80 })
    print(nums.first { $0 > 20 }!)
    print(nums.firstIndex { $0 > 20 }!)
    print(nums.filter { $0 == 7 }.count)
    var sorted = copy nums
    sorted.sort()
    print(sorted)
    print(Array(Set(nums)).sorted())
    print(nums.enumerated().map { $0.offset * $0.element })
    print(zip(copy nums, nums.dropFirst()).map { $1 - $0 })
    print(nums.compactMap { $0 > 20 ? $0 : nil })
    print([[1, 2], [3], []].flatMap { $0 })
    var m = copy nums
    m.removeAll { $0 < 10 }
    print(m)
    print(nums.split(separator: 7).map { Array($0) })
}

run()
