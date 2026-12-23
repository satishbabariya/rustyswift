// error: 'nonisolated' cannot be applied to mutable stored properties
// error: aborting due to 5 previous errors
// not-error: 'g2'
// Swift's rule: a mutable stored property cannot be `nonisolated` where it would otherwise be
// isolated or shared (a global, a `static var`, an actor's or a global actor's type's `var`, a
// local). `nonisolated(unsafe)` and an instance `var` of another struct or class are fine.
nonisolated var g1 = 0
nonisolated(unsafe) var g2 = 0
struct S { nonisolated var a = 0; nonisolated static var b = 0 }
final class C { nonisolated var c = 0 }
actor A { nonisolated var d = 0; nonisolated let e = 0; nonisolated var f: Int { 1 } }
@MainActor class M { nonisolated var h = 0 }
func f() { nonisolated var local = 0; local += 1 }
print(g1, g2)
