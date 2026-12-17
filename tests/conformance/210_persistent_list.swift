// A generic persistent linked list as an indirect enum with recursive methods: prepend,
// reverse, map, fold, take, and merging two sorted lists; Int and String instances.
// Ownership: `borrowing` parameters and `copy` where a list is reused (valid Swift 5.9+).
indirect enum List<T> {
    case empty
    case cons(T, List<T>)

    var count: Int {
        switch self {
        case .empty: return 0
        case .cons(_, let rest): return 1 + rest.count
        }
    }

    func fold<R>(_ initial: R, _ f: (R, T) -> R) -> R {
        switch self {
        case .empty: return initial
        case .cons(let head, let rest): return rest.fold(f(initial, head), f)
        }
    }

    func map<U>(_ f: (T) -> U) -> List<U> {
        switch self {
        case .empty: return .empty
        case .cons(let head, let rest): return .cons(f(head), rest.map(f))
        }
    }

    func reversed() -> List<T> {
        fold(List<T>.empty) { acc, x in .cons(x, acc) }
    }

    func take(_ n: Int) -> List<T> {
        if n <= 0 {
            return .empty
        }
        switch self {
        case .empty: return .empty
        case .cons(let head, let rest): return .cons(head, rest.take(n - 1))
        }
    }
}

func fromArray<T>(_ xs: [T]) -> List<T> {
    var l = List<T>.empty
    for x in xs.reversed() {
        l = .cons(x, l)
    }
    return l
}

func merge(_ a: List<Int>, _ b: List<Int>) -> List<Int> {
    switch (copy a, copy b) {
    case (.empty, _): return b
    case (_, .empty): return a
    case (.cons(let x, let xs), .cons(let y, let ys)):
        return x <= y ? .cons(x, merge(xs, b)) : .cons(y, merge(a, ys))
    }
}

func show<T>(_ l: borrowing List<T>, _ f: (T) -> String) -> String {
    "[" + l.fold([String]()) { acc, x in acc + [f(x)] }.joined(separator: " ") + "]"
}

let nums = fromArray([3, 1, 4, 1, 5, 9, 2, 6])
print(show(nums) { "\($0)" }, nums.count)
print(show(nums.reversed()) { "\($0)" })
print(nums.fold(0, +), nums.fold(1) { $0 * $1 })
let squares = nums.map { $0 * $0 }
print(show(squares.take(3)) { "\($0)" }, squares.take(100).count)
let names = fromArray(["ada", "bo", "cyrus"])
print(show(names.map { $0.uppercased() }) { $0 }, names.fold(0) { $0 + $1.count })
let merged = merge(fromArray([1, 4, 7, 10]), fromArray([2, 3, 8]))
print(show(merged) { "\($0)" })
print(show(List<Int>.empty) { "\($0)" }, List<String>.empty.count)
