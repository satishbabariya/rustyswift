// A private member is visible only in its type's declaration and the type's extensions in the
// same file (SE-0169), not elsewhere in the file.
// error: 'count' is inaccessible due to 'private' protection level
// error: 'peek' is inaccessible due to 'private' protection level
// error: 'code' is inaccessible due to 'private' protection level
// error: 'subscript' is inaccessible due to 'private' protection level
// error: 'Counter' initializer is inaccessible due to 'private' protection level
// error: 'Pair' initializer is inaccessible due to 'private' protection level
// error: the memberwise initializer of `Pair` is `private`, as a stored property is
// not-error: 'Defaults' initializer
// error: a `private` member is visible only in the declaration of `Counter` and its extensions in the same file; use `fileprivate` for the whole file
// not-error: 'total'
// not-error: 'current'
struct Counter {
    private var count = 0
    private(set) var total = 0
    private func peek() -> Int { count }
    private subscript(i: Int) -> Int { count + i }
    private init(start: Int) { count = start }
    init() {}
}
extension Counter {
    func current() -> Int { count + peek() + self[0] }
}
// a private stored property makes the memberwise initializer private (not the one without
// arguments, when every property has a default)
struct Pair { private var a: Int; var b: Int }
struct Defaults { private var a = 1; var b = 2 }
enum Mode {
    case a
    private static var code = 1
}
func outside(_ c: Counter) -> Int {
    c.count + c.peek() + c[1]
}
var c = Counter()
c.count = 3
print(c.total, c.current(), Mode.code, Counter(start: 2).total, Pair(a: 1, b: 2).b, Defaults().b)
