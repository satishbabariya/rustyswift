// Key paths as values: `KeyPath`, `WritableKeyPath` and `ReferenceWritableKeyPath`, read and
// written through `x[keyPath:]` on structs, classes, enums, tuples and Arrays; components that
// are optional chains, force unwraps, subscripts, `.self` and computed properties; key paths
// stored, kept in collections, compared, hashed, appended and passed to generic functions.

struct Address {
    var city: String
    let zip: Int
    var tags: [String] = []
}

struct Person {
    var name: String
    var age: Int
    var address: Address?
    var scores: [String: Int] = [:]
    var history: [Int] = []

    var doubledAge: Int { age * 2 }
    var years: Int {
        get { age }
        set { age = newValue }
    }

    mutating func bump(_ kp: WritableKeyPath<Person, Int>, by n: Int) {
        self[keyPath: kp] += n
    }

    func value<V>(at kp: KeyPath<Person, V>) -> V {
        self[keyPath: kp]
    }
}

// reading and writing a stored value
var ana = Person(name: "Ana", age: 31, address: Address(city: "Oslo", zip: 150), scores: ["math": 3], history: [1, 2, 3])
let nameKP = \Person.name
let ageKP = \Person.age
print(ana[keyPath: nameKP], ana[keyPath: ageKP], ana[keyPath: \Person.address!.city])
ana[keyPath: nameKP] = "Anna"
ana[keyPath: ageKP] += 1
ana[keyPath: \Person.address!.city] += "!"
print(ana.name, ana.age, ana.address!.city)

// a contextual root
let typed: KeyPath<Person, Int> = \.age
let writable: WritableKeyPath<Person, String> = \.name
ana[keyPath: writable] = "Ana"
print(ana[keyPath: typed], ana[keyPath: \.name])

// computed properties: read-only, and with a setter
print(ana[keyPath: \Person.doubledAge])
ana[keyPath: \Person.years] = 40
print(ana.age)

// optional chaining is read-only and optional; a force unwrap is writable
let cityKP = \Person.address?.city
var bo = Person(name: "Bo", age: 25, address: nil)
print(ana[keyPath: cityKP] ?? "none", bo[keyPath: cityKP] ?? "none")
bo.address = Address(city: "Rome", zip: 100)
print(bo[keyPath: cityKP] ?? "none", bo[keyPath: \Person.address?.zip] ?? 0)

// subscripts: Array elements and Dictionary values, with arguments evaluated when the path is made
var index = 1
let element = \Person.history[index]
index = 2
print(ana[keyPath: element])
ana[keyPath: element] = 20
let math = \Person.scores["math"]
print(ana[keyPath: math] ?? -1)
ana[keyPath: math] = 9
ana[keyPath: \Person.scores["art"]] = 4
print(ana.history, ana.scores["math"]!, ana.scores["art"]!)

// changes below the value: mutating methods, members, nested subscripts, inout
ana[keyPath: \Person.history].append(4)
ana[keyPath: \Person.address!.tags].append("north")
ana[keyPath: \Person.address!].city = "Bergen"
ana[keyPath: \Person.history][0] = 100
func triple(_ x: inout Int) { x *= 3 }
triple(&ana[keyPath: ageKP])
print(ana.history, ana.address!.tags, ana.address!.city, ana.age)

// `.self`, tuples and Arrays as roots
var numbers = [5, 6, 7]
numbers[keyPath: \[Int].[1]] = 60
numbers[keyPath: \.self] += [8]
print(numbers, numbers[keyPath: \[Int].count])
var point = (x: 1, y: 2)
point[keyPath: \(x: Int, y: Int).y] = 20
print(point.x, point.y)
var grid = [[1, 2], [3, 4]]
grid[keyPath: \[[Int]].[1][0]] = 30
print(grid)

// methods taking key paths
ana.bump(\.age, by: 1)
ana.bump(\Person.years, by: 2)
print(ana.age, ana.value(at: \.name), ana.value(at: \.history.count))

// classes: reference-writable paths need no mutable root
class Animal {
    var name: String
    let legs: Int
    init(name: String, legs: Int) {
        self.name = name
        self.legs = legs
    }
}

class Dog: Animal {
    var tricks = 0
    var owner = Person(name: "Cy", age: 50, address: nil)
}

let rex = Dog(name: "Rex", legs: 4)
let tricksKP: ReferenceWritableKeyPath<Dog, Int> = \.tricks
rex[keyPath: tricksKP] = 2
rex[keyPath: tricksKP] += 1
rex[keyPath: \Dog.owner.name] = "Dee"
rex[keyPath: \Dog.name] = "Rexy"
print(rex.tricks, rex.owner.name, rex.name, rex[keyPath: \Dog.legs])
let animalName = \Animal.name
let animals: [Animal] = [rex, Animal(name: "Tom", legs: 4)]
print(animals.map { $0[keyPath: animalName] })

// a struct holding a class reference: writing through the reference
struct Kennel {
    let dog: Dog
}
let kennel = Kennel(dog: rex)
kennel[keyPath: \Kennel.dog.tricks] = 10
print(rex.tricks)

// enums and generic types
enum Shape {
    case circle(Double)
    case square(Double)
    var area: Double {
        switch self {
        case .circle(let r): return 3 * r * r
        case .square(let s): return s * s
        }
    }
}
let areaKP = \Shape.area
print([Shape.circle(1), .square(2)].map { $0[keyPath: areaKP] })

struct Box<T> {
    var value: T
}
var box = Box(value: 3)
box[keyPath: \Box<Int>.value] = 4
let boxValue: WritableKeyPath<Box<Int>, Int> = \.value
box[keyPath: boxValue] *= 10
print(box.value)

// key paths passed to generic functions
let people = [
    Person(name: "Ana", age: 31, address: Address(city: "Oslo", zip: 150)),
    Person(name: "Bo", age: 25, address: nil),
    Person(name: "Cy", age: 40, address: Address(city: "Bern", zip: 300)),
]

func sorted<T, V: Comparable>(_ xs: [T], by kp: KeyPath<T, V>) -> [T] {
    return xs.sorted { $0[keyPath: kp] < $1[keyPath: kp] }
}

func values<T, V>(_ xs: [T], _ kp: KeyPath<T, V>) -> [V] {
    var out: [V] = []
    for x in xs {
        out.append(x[keyPath: kp])
    }
    return out
}

func setAll<T, V>(_ xs: inout [T], _ kp: WritableKeyPath<T, V>, to v: V) {
    for i in 0..<xs.count {
        xs[i][keyPath: kp] = v
    }
}

print(sorted(people, by: \.age).map(\.name))
print(sorted(people, by: \Person.name).map(\.age))
print(values(people, \.address?.city))
var everyone = people
setAll(&everyone, \.age, to: 18)
print(everyone.map(\.age))

// stored in properties and collections, returned from functions, captured by closures
struct Column {
    let title: String
    let path: KeyPath<Person, String>
}
let columns = [Column(title: "Name", path: \.name), Column(title: "Initial", path: \Person.name.first!.description)]
for c in columns {
    print(c.title, people[2][keyPath: c.path])
}
let paths: [KeyPath<Person, Int>] = [\.age, \.doubledAge, \.history.count]
print(paths.map { people[0][keyPath: $0] })
func agePath() -> WritableKeyPath<Person, Int> {
    return \.age
}
var cy = people[2]
cy[keyPath: agePath()] -= 10
let twice = { (kp: KeyPath<Person, Int>) -> Int in cy[keyPath: kp] * 2 }
print(cy.age, twice(\.age))

// appending
struct Team {
    var lead: Person
    var mascot: Dog
}
var team = Team(lead: people[1], mascot: rex)
let lead = \Team.lead
let leadName = lead.appending(path: \.name)
team[keyPath: leadName] = "Bob"
let mascotTricks = (\Team.mascot).appending(path: \Dog.tricks)
let fixedTeam = team
fixedTeam[keyPath: mascotTricks] = 99
print(team.lead.name, rex.tricks, team[keyPath: lead.appending(path: \.age)])

// equality, hashing and descriptions
print(nameKP == \Person.name, nameKP == \Person.address!.city, \Person.history[0] == \Person.history[1])
print(leadName == \Team.lead.name)
let unique: Set<KeyPath<Person, String>> = [\Person.name, \.name, \Person.address!.city]
print(unique.count)
let labels: [KeyPath<Person, Int>: String] = [\Person.age: "age", \Person.doubledAge: "double"]
print(labels[\Person.age]!, labels[\.doubledAge]!)
print(nameKP, \Person.address?.city, \Person.address!.zip, leadName)

// key paths as functions are unchanged
print(people.map(\.name), people.compactMap(\.address?.city), people.map(\.self.age))
