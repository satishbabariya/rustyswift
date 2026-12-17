import Runners

// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// Client types adopting a library's protocols whose members take closures: one the library uses
// as `any Runner`, one it does not (#380).
struct R: Runner {
    func run(_ f: (Int) -> Int) -> Int { f(5) }
}
print(runAll([R(), R()]))
print(R().run { $0 * 3 })
func viaGeneric<T: Runner>(_ t: T) -> Int { t.run { $0 - 1 } }
print(viaGeneric(R()))
struct Mine: Unused {
    func each(_ f: (String) -> Void) { f("mine"); f("again") }
    var label: String { "M" }
}
let us: [any Unused] = [Box(), Mine()]
for u in borrow us { u.each { print(u.label, $0) } }
