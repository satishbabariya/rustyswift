// error: type 'Pl' does not conform to protocol 'Hashable'
// not-error: Equatable
// not-error: count
// A class that is `Equatable` but not `Hashable`, as a `Set` element or a `Dictionary` key
// (#402): reported where the type is written, as Swift does.
final class Pl: Equatable {
    static func == (a: Pl, b: Pl) -> Bool { true }
}

let t: Set<Pl> = [Pl()]
let d: [Pl: Int] = [:]
print(t.count, d.count)
