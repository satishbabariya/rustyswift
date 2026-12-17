// Sorting with custom comparators: a tuple-based multi-key ordering, a descending key with
// ascending tie-break, a hand-written stable insertion sort parameterised by a closure, and
// ranking with shared positions for ties.
// Ownership: values are reused with `copy` (valid Swift 5.9+).
struct Runner {
    let name: String
    let club: String
    let seconds: Int
}

func insertionSort<T>(_ xs: [T], by less: (T, T) -> Bool) -> [T] {
    var a = xs
    var i = 1
    while i < a.count {
        let item = a[i]
        var j = i - 1
        while j >= 0 && less(copy item, copy a[j]) {
            a[j + 1] = a[j]
            j -= 1
        }
        a[j + 1] = copy item
        i += 1
    }
    return a
}

let runners = [
    Runner(name: "Kim", club: "Bay", seconds: 1520),
    Runner(name: "Ade", club: "Hill", seconds: 1488),
    Runner(name: "Lou", club: "Bay", seconds: 1488),
    Runner(name: "Mia", club: "Hill", seconds: 1601),
    Runner(name: "Bo", club: "Dale", seconds: 1520),
    Runner(name: "Cal", club: "Bay", seconds: 1455),
]

let byClubThenTime = runners.sorted { ($0.club, $0.seconds, $0.name) < ($1.club, $1.seconds, $1.name) }
print(byClubThenTime.map { "\($0.club)/\($0.name)" }.joined(separator: " "))

let slowestFirst = runners.sorted {
    if $0.seconds != $1.seconds {
        return $0.seconds > $1.seconds
    }
    return $0.name < $1.name
}
print(slowestFirst.map { $0.name }.joined(separator: " "))

let stableByTime = insertionSort(copy runners) { $0.seconds < $1.seconds }
print(stableByTime.map { $0.name }.joined(separator: " "))
let stableByClubLength = insertionSort(copy runners) { $0.club.count < $1.club.count }
print(stableByClubLength.map { $0.name }.joined(separator: " "))

var rank = 0
var previous = -1
for (i, r) in stableByTime.enumerated() {
    if r.seconds != previous {
        rank = i + 1
        previous = r.seconds
    }
    let m = r.seconds / 60
    let s = r.seconds % 60
    let pad = s < 10 ? "0" : ""
    print("\(rank). \(r.name) \(m):\(pad)\(s)")
}
let words = ["delta", "Alpha", "charlie", "Bravo", "alpha"]
print(words.sorted())
print(words.sorted { $0.lowercased() < $1.lowercased() || ($0.lowercased() == $1.lowercased() && $0 < $1) })
print(insertionSort([5, 3, 8, 1, 9, 2]) { $0 > $1 })
