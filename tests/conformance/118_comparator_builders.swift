// Ownership: `then` passes each element to two comparisons, so it passes `copy a` (valid Swift 5.9+).
// Closures as values: comparator builders combined with `then`, reversed comparators,
// key-path-like accessors as closures, and closures stored in struct properties.
struct Employee {
    let name: String
    let dept: String
    let salary: Int
    let age: Int
}

typealias Comparator<T> = (T, T) -> Bool

func by<T, K: Comparable>(_ key: @escaping (T) -> K) -> Comparator<T> {
    return { key($0) < key($1) }
}

func reversed<T>(_ c: @escaping Comparator<T>) -> Comparator<T> {
    return { c($1, $0) }
}

func then<T>(_ first: @escaping Comparator<T>, _ second: @escaping Comparator<T>) -> Comparator<T> {
    return { a, b in
        if first(copy a, copy b) { return true }
        if first(copy b, copy a) { return false }
        return second(a, b)
    }
}

struct Report {
    var title: String
    var filter: (Employee) -> Bool
    var order: Comparator<Employee>
    var format: (Employee) -> String

    func run(_ staff: [Employee]) -> String {
        let rows = staff.filter(filter).sorted(by: order).map(format)
        return title + ": " + rows.joined(separator: ", ")
    }
}

let staff = [
    Employee(name: "ann", dept: "eng", salary: 120, age: 34),
    Employee(name: "bob", dept: "ops", salary: 90, age: 45),
    Employee(name: "cy", dept: "eng", salary: 120, age: 29),
    Employee(name: "dee", dept: "eng", salary: 150, age: 41),
    Employee(name: "eve", dept: "ops", salary: 90, age: 38),
]
let bySalaryDescThenName = then(reversed(by { (e: Employee) in e.salary }), by { (e: Employee) in e.name })
print(staff.sorted(by: bySalaryDescThenName).map { $0.name })
let byDeptThenAge = then(by { (e: Employee) in e.dept }, reversed(by { (e: Employee) in e.age }))
print(staff.sorted(by: byDeptThenAge).map { "\($0.dept)/\($0.age)" })
let reports = [
    Report(title: "eng", filter: { $0.dept == "eng" }, order: by { $0.age }, format: { $0.name }),
    Report(title: "rich", filter: { $0.salary >= 120 }, order: bySalaryDescThenName, format: { "\($0.name)=\($0.salary)" }),
    Report(title: "none", filter: { _ in false }, order: by { $0.name }, format: { $0.name }),
]
for r in reports {
    print(r.run(copy staff))
}
