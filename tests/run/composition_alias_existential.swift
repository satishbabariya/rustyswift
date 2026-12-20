// A composition typealias as a value type: `any Person`
protocol Named { var name: String { get } }
protocol Aged { var age: Int { get } }
typealias Person = Named & Aged
struct P: Person { let name: String; let age: Int }
struct Q: Named, Aged { let name: String; var age: Int { 9 } }
func show(_ p: any Person) -> String { "\(p.name):\(p.age)" }
let people: [any Person] = [P(name: "a", age: 1), Q(name: "b")]
let one: any Person = Q(name: "c")
print(people.map(show), show(one), people.map { $0.age }.reduce(0, +))
let n: any Named = one
print(n.name)
