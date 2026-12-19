// A generic type built without its type arguments where the context fixes them to an Optional:
// the argument is promoted (`W(wrappedValue: "zz")` as a `W<String?>`)
@propertyWrapper
struct W<T> { var wrappedValue: T }

final class Holder<T> {
    var v: T
    init(_ v: T) { self.v = v }
}

struct S {
    @W var name: String? = "zz"
    @W var n: Int? = nil
    var b: W<Double?> = W(wrappedValue: 1.5)
}

func take(_ b: W<Int?>) -> Int { b.wrappedValue ?? -1 }
func make() -> W<Int?> { W(wrappedValue: 4) }

var w = W<String?>(wrappedValue: nil)
print(w.wrappedValue ?? "nil")
w = W(wrappedValue: "zz")
print(w.wrappedValue ?? "nil")
print(take(W(wrappedValue: 3)), take(W(wrappedValue: nil)))
let x: W<String?> = W(wrappedValue: "a")
print(x.wrappedValue!)

var s = S()
print(s.name ?? "-", s.n ?? -1, s.b.wrappedValue ?? 0)
s.name = nil
s.b = W(wrappedValue: 2.5)
print(s.name ?? "-", s.b.wrappedValue ?? 0)

let arr: [W<String?>] = [W(wrappedValue: "x"), W(wrappedValue: nil)]
print(arr.map { $0.wrappedValue ?? "nil" })
print(make().wrappedValue!)
let h: Holder<Int?> = Holder(7)
print(h.v!)
let o: W<Int?>? = W(wrappedValue: 9)
print(o?.wrappedValue ?? 0)
