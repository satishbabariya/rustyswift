// #111: a struct holding class references derives Debug and prints them
// #112: `$0.prop` in closures over arrays of class instances
// #118: Set.insert returns (inserted:, memberAfterInsert:)
final class Counter {
    var value = 0
}
struct Holder {
    let name: String
    let counter: Counter
}
final class Item {
    let sku: String
    init(sku: String) { self.sku = sku }
}
struct Catalog {
    var items: [String: Item] = [:]
    var list: [Item] = []
}

final class Book {
    var title: String
    var pages: Int
    var borrower: String?
    init(_ title: String, pages: Int) {
        self.title = title
        self.pages = pages
    }
}

func run() {
    let h = Holder(name: "h", counter: Counter())
    h.counter.value += 1
    print(h.counter.value)
    print(h)

    var c = Catalog()
    c.items["b"] = Item(sku: "b")
    c.list.append(Item(sku: "x"))
    print(c.items.count, c.list.count)

    let books = [Book("Dune", pages: 412), Book("Emma", pages: 320), Book("Ulysses", pages: 730)]
    books[1].borrower = "ann"
    print(books.map { $0.title })
    print(books.filter { $0.borrower == nil }.count)
    print(books.contains { $0.borrower != nil })
    print(books.sorted { $0.pages < $1.pages }.map { $0.title })
    print(books.reduce(0) { $0 + $1.pages })
    print(books.first { $0.pages > 400 }!.title)
    books.forEach { $0.pages += 1 }
    print(books.map { b in b.pages })
    print(books.min { a, b in a.pages < b.pages }!.title)

    var seen = Set<Int>()
    let first = seen.insert(5)
    let again = seen.insert(5)
    print(first.inserted, again.inserted, again.memberAfterInsert)
    if !seen.insert(6).inserted { print("dup") } else { print("new") }
    var names = [String: Int]()
    names["a"] = 1
    print(names.count)
}
run()
