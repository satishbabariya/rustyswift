// A generic persistent linked list as an indirect enum.
indirect enum List<T> {
    case empty
    case cons(T, List<T>)
}

extension List {
    var count: Int {
        switch self {
        case .empty: return 0
        case .cons(_, let tail): return 1 + tail.count
        }
    }

    func toArray() -> [T] {
        switch self {
        case .empty: return []
        case let .cons(h, t): return [h] + t.toArray()
        }
    }

    func map<U>(_ f: (T) -> U) -> List<U> {
        switch self {
        case .empty: return .empty
        case let .cons(h, t): return .cons(f(h), t.map(f))
        }
    }
}

func fromArray<T>(_ xs: [T]) -> List<T> {
    var list = List<T>.empty
    for x in xs.reversed() {
        list = .cons(x, list)
    }
    return list
}

func sum(_ l: List<Int>) -> Int {
    if case let .cons(h, t) = l {
        return h + sum(t)
    }
    return 0
}

let l = fromArray([1, 2, 3, 4])
print(l.count)
print(l.toArray())
print(l.map { $0 * $0 }.toArray())
print(fromArray(["a", "b"]).map { $0.uppercased() }.toArray())
print(sum(l))
print(List<Int>.empty.toArray().isEmpty)
