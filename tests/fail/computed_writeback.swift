// error: cannot use mutating member on immutable value: 'ro' is a get-only property
// error: changing 'maybe' in place here (it has a setter or observers) is not supported in rustyswift yet (#366)
// error: overlapping accesses to 't.hits', but modification requires exclusive access
// error: cannot assign to property: 'ro' is a get-only property
// not-error: E0
struct S {
    var store: [Int] = []
    var ro: [Int] { store }
    var maybe: [Int]? {
        get { store.isEmpty ? nil : store }
        set { store = newValue ?? [] }
    }
}

struct Tracker {
    var hits: [Int] = [0, 1] {
        didSet { print(hits) }
    }
}


var s = S()
s.ro.append(1)
s.ro[0] = 2
s.maybe?.append(3)
var t = Tracker()
swap(&t.hits[0], &t.hits[1])
s.ro = [5]
