// error: cannot assign through subscript: 'ages' is a read-only key path
// error: cannot assign through subscript: key path is read-only
// error: left side of mutating operator isn't mutable: 'id' is a read-only key path
// error: cannot use mutating member on immutable value: 'list' is a read-only key path
// error: cannot pass immutable value as inout argument: key path is read-only
// error: cannot assign to property: 'inner' is a read-only key path
// error: cannot assign through subscript: 'city' is a read-only key path
// not-error: ts_set
// not-error: KeyPath::
struct Inner { var v: Int }
struct Record {
    let id: Int
    var age: Int
    var list: [Int]
    var inner: Inner
    var address: String?
    var doubled: Int { age * 2 }
}
var r = Record(id: 1, age: 2, list: [], inner: Inner(v: 0), address: nil)
let ages: KeyPath<Record, Int> = \.age
r[keyPath: ages] = 3
r[keyPath: \Record.doubled] = 4
let id = \Record.id
r[keyPath: id] += 1
let list: KeyPath<Record, [Int]> = \.list
r[keyPath: list].append(5)
func bump(_ x: inout Int) { x += 1 }
bump(&r[keyPath: \Record.id])
let inner: KeyPath<Record, Inner> = \.inner
r[keyPath: inner].v = 6
let city = \Record.address?.count
r[keyPath: city] = 7
