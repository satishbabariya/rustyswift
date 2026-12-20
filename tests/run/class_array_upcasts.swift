// An Array of a class converts to an Array of `AnyObject` or of a class-constrained protocol
// (`[any Named]`), as Swift's covariant Array upcast does: in an annotated `let`, an argument, a
// `return`, an assignment, `as`, `+=` and `append(contentsOf:)`. The elements are the same
// objects (`===`), and `as?` gets them back. An Array of a subclass also appends to an Array
// of its superclass.
protocol Named: AnyObject { var name: String { get } }
class Animal: Named { var name: String { "animal" } }
final class Dog: Animal { override var name: String { "dog" } }
final class Tag { let n: Int; init(_ n: Int) { self.n = n } }
final class Box<T> { let v: T; init(_ v: T) { self.v = v } }

let tags = [Tag(1), Tag(2)]
let objects: [AnyObject] = tags
print(objects.count, objects[0] === tags[0], objects[1] === tags[0])
for o in tags as [AnyObject] {
    if let t = o as? Tag { print("tag", t.n) }
}
func count(_ xs: [AnyObject]) -> Int { xs.count }
print(count(tags))

let animals: [Animal] = [Dog(), Animal()]
let animalObjects: [AnyObject] = animals
print(animalObjects.count, animalObjects[0] === animals[0])
let named: [any Named] = animals
print(named.map { $0.name })
let dogs = [Dog(), Dog()]
let namedDogs: [any Named] = dogs
print(namedDogs.map { $0.name })

let boxes = [Box(10), Box(20)]
let boxObjects: [AnyObject] = boxes
print((boxObjects[1] as? Box<Int>)?.v ?? 0)

func everything() -> [AnyObject] { return dogs }
print(everything().count)

final class Shelf { var items: [AnyObject] = [] }
let shelf = Shelf()
shelf.items = boxes
shelf.items += dogs
shelf.items.append(contentsOf: tags)
print(shelf.items.count)

var zoo: [Animal] = []
zoo.append(contentsOf: dogs)
zoo += dogs
zoo.insert(contentsOf: [Animal()], at: 0)
print(zoo.map { $0.name })

// from an Array of a class-constrained protocol
let namedObjects = named as [AnyObject]
print(namedObjects.count, namedObjects[0] === animals[0])
