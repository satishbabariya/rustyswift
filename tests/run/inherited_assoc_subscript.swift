protocol Event { var p: Double { get } }
struct A: Event { let p: Double }
func project<T, U>(_ x: T, _ f: (T) -> U) -> U { f(x) }
let event: any Event = A(p: 1.5)
print(project(event) { $0.p } + 1)
protocol Parent { associatedtype Element }
protocol Child: Parent { subscript(i: Int) -> Element { get } }
struct Arr: Child { var xs: [String]; subscript(i: Int) -> String { xs[i] } }
func first<C: Child>(_ c: C) -> C.Element { c[0] }
print(first(Arr(xs: ["q"])))
