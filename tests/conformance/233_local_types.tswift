// Local types: helper structs and enums declared inside the functions that use them, a local
// type that shadows another in an inner scope, and a local type inside a method that uses its
// enclosing type's nested type.
func wordReport(_ text: String) -> [String] {
    enum Length: String {
        case short, medium, long

        init(_ word: String) {
            switch word.count {
            case 0...3: self = .short
            case 4...6: self = .medium
            default: self = .long
            }
        }
    }
    struct Entry: Comparable {
        let word: String
        let count: Int

        static func < (a: Entry, b: Entry) -> Bool {
            a.count != b.count ? a.count > b.count : a.word < b.word
        }
    }

    var counts: [String: Int] = [:]
    for w in text.split(separator: " ") {
        counts[String(w), default: 0] += 1
    }
    var entries: [Entry] = []
    for (w, c) in counts {
        entries.append(Entry(word: w, count: c))
    }
    return entries.sorted().prefix(3).map { "\($0.word) x\($0.count) (\(Length($0.word).rawValue))" }
}

func median(_ values: [Double]) -> Double? {
    struct Sorted {
        let items: [Double]
        init(_ xs: [Double]) { items = xs.sorted() }
        var middle: Double? {
            if items.isEmpty { return nil }
            let m = items.count / 2
            return items.count % 2 == 1 ? items[m] : (items[m - 1] + items[m]) / 2
        }
    }
    return Sorted(values).middle
}

struct Inventory {
    enum Category { case tool, food }
    var items: [(name: String, category: Category, price: Int)] = []

    func summary() -> String {
        struct Totals {
            var tools = 0
            var food = 0
            mutating func add(_ c: Category, _ price: Int) {
                switch c {
                case .tool: tools += price
                case .food: food += price
                }
            }
        }
        var t = Totals()
        for i in items.indices {
            t.add(items[i].category, items[i].price)
        }
        return "tools: \(t.tools), food: \(t.food)"
    }
}

func shadowing() -> String {
    struct Label { let text: String }
    var parts = [Label(text: "outer").text]
    do {
        struct Label { let id: Int }
        parts.append("inner \(Label(id: 2).id)")
    }
    parts.append(Label(text: "outer again").text)
    return parts.joined(separator: ", ")
}

for line in wordReport("the cat saw the other cat near the barn") {
    print(line)
}
print(median([5, 1, 4, 2]) ?? 0, median([]) == nil)
var inv = Inventory()
inv.items.append((name: "hammer", category: .tool, price: 12))
inv.items.append((name: "apple", category: .food, price: 1))
inv.items.append((name: "saw", category: .tool, price: 20))
print(inv.summary())
print(shadowing())
