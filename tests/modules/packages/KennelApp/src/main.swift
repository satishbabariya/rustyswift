import Kennel
class Cat: Animal { override func sound() -> String { "meow" } }
let zs: [Animal] = [Dog(id: 1), Cat(id: 2), Animal(id: 3)]
for z in zs { print(z.id, z.sound()) }
print(index(zs))
func local<T: Identifiable>(_ x: T) -> T.ID { x.id }
print(local(Cat(id: 9)), local(Dog(id: 4)))
