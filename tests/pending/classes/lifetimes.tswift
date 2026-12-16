// deinit runs when the last strong reference goes away. A strong reference cycle
// leaks, as in Swift; an `unowned` back-reference does not form a cycle.

final class Person {
    let name: String
    var apartment: Apartment?

    init(name: String) {
        self.name = name
        print("\(name) is being initialized")
    }

    deinit {
        print("\(name) is being deinitialized")
    }
}

final class Apartment {
    let unit: String
    var tenant: Person?

    init(unit: String) {
        self.unit = unit
    }

    deinit {
        print("Apartment \(unit) is being deinitialized")
    }
}

final class Customer {
    let name: String
    var card: CreditCard?

    init(name: String) {
        self.name = name
    }

    deinit {
        print("\(name) is being deinitialized")
    }
}

final class CreditCard {
    let number: Int
    unowned let customer: Customer

    init(number: Int, customer: Customer) {
        self.number = number
        self.customer = customer
    }

    deinit {
        print("Card #\(number) is being deinitialized")
    }
}

func strongCycle() {
    let john = Person(name: "John")
    let unit4A = Apartment(unit: "4A")
    john.apartment = copy unit4A
    unit4A.tenant = copy john
    print("\(john.name) lives in \(john.apartment!.unit)")
}

func unownedReference() {
    let jane = Customer(name: "Jane")
    jane.card = CreditCard(number: 1234_5678_9012_3456, customer: copy jane)
    print("\(jane.card!.customer.name) holds card #\(jane.card!.number)")
}

func run() {
    var temporary: Person? = Person(name: "Temp")
    temporary = nil
    print("after temporary")
    strongCycle()
    print("after strongCycle: John and 4A leaked")
    unownedReference()
    print("done")
}

run()
