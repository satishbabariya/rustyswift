// Classes with shared state: two shops hold references to the same Warehouse, so stock
// changes made through one are visible through the other; identity is checked with ===.
// Ownership: class references and reused String parameters are passed with `copy`
// (valid Swift 5.9+).
final class Warehouse {
    let name: String
    var stock: [String: Int] = [:]
    var log: [String] = []
    init(name: String) {
        self.name = name
    }
    func add(_ item: String, _ qty: Int) {
        stock[copy item, default: 0] += qty
        log.append("+\(qty) \(item)")
    }
    func take(_ item: String, _ qty: Int) -> Bool {
        let have = stock[item] ?? 0
        if have < qty {
            log.append("!\(qty) \(item)")
            return false
        }
        stock[copy item] = have - qty
        log.append("-\(qty) \(item)")
        return true
    }
}

final class Shop {
    let label: String
    let source: Warehouse
    var sold = 0
    init(label: String, source: Warehouse) {
        self.label = label
        self.source = source
    }
    func sell(_ item: String, _ qty: Int) {
        if source.take(copy item, qty) {
            sold += qty
            print("\(label) sold \(qty) \(item)")
        } else {
            print("\(label) could not sell \(qty) \(item)")
        }
    }
}

let central = Warehouse(name: "central")
let other = Warehouse(name: "other")
central.add("apple", 10)
central.add("pear", 3)
let north = Shop(label: "north", source: copy central)
let south = Shop(label: "south", source: copy central)
let east = Shop(label: "east", source: copy other)
north.sell("apple", 4)
south.sell("apple", 5)
north.sell("apple", 2)
south.sell("pear", 3)
east.sell("pear", 1)
other.add("pear", 2)
east.sell("pear", 1)
print(north.source === south.source, north.source === east.source)
for key in central.stock.keys.sorted() {
    print("\(key): \(central.stock[key]!)")
}
print(central.log.joined(separator: ", "))
print(other.log.joined(separator: ", "))
print(north.sold + south.sold + east.sold)
