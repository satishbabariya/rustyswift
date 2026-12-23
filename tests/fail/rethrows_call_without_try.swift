// error: call can throw but is not marked with 'try'
// error: call is to 'rethrows' method `sorted`, but its closure argument can throw
// error: call is to 'rethrows' method `reduce`, but its closure argument can throw
// error: call is to 'rethrows' method `map`, but its closure argument can throw
// not-error: Result
// not-error: ts_rethrows
enum KeyError: Error { case negative }
func key(_ x: Int) throws -> Int {
    if x < 0 { throw KeyError.negative }
    return x
}
func ordered(_ xs: [Int]) throws -> [Int] {
    xs.sorted { try key($0) < key($1) }
}
func total(_ xs: [Int]) throws -> Int {
    xs.reduce(0) { try $0 + key($1) }
}
func keys(_ xs: [Int]) throws -> [Int] {
    xs.map { try key($0) }
}
print(try ordered([2, 1]), try total([1]), try keys([1]))
