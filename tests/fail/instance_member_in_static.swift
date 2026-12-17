// An instance member named in a `static func` gets Swift's wording, not rustc's "cannot find
// value" (#327).
// error: instance member 'calls' cannot be used on type 'Parser'
// error: instance member 'bump' cannot be used on type 'Parser'
// error: instance member 'v' cannot be used on type 'Box'
// error: instance member 'get' cannot be used on type 'Box'
// not-error: cannot find
struct Parser {
    var calls = 0
    func bump() -> Int { calls + 1 }
    static func count() -> Int { calls }
    static func go() -> Int { bump() }
}
class Box {
    var v = 1
    func get() -> Int { v }
    static func peek() -> Int { v + get() }
}
print(Parser.count(), Parser.go(), Box.peek())
