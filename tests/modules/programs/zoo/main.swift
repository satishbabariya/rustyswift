let dog = Dog(name: "Rex")
let cat = Cat(name: "Tom")
print(dog.greet())
print(cat.greet(), cat.lives)
print(kind(), dogKind(), describeLegs())

let shelter = Shelter()
shelter.admit(dog.name)
shelter.admit(cat.name)
print(shelter.animals)

let zoo: [any Animal] = [Dog(name: "Rex"), Cat(name: "Tom"), Parrot(name: "Polly")]
let copied = copy zoo
print(copied.map { $0.sound() }, zoo[2].name)
