// Initializers from protocol extensions, on concrete types and through a refined protocol;
// composition typealiases in conformance lists and generic bounds
protocol HasCount { init(count: Int); var count: Int { get } }
extension HasCount { init() { self.init(count: 7) } }
protocol Decodes { init?(text: String) }
protocol Counted: Decodes { init(count: Int) }
extension Counted { init?(text: String) { guard let v = Int(text) else { return nil }; self.init(count: v) } }
protocol Named { var name: String { get } }

typealias Record = HasCount & Named

struct Item: Record, Counted {
    var count: Int
    var name: String { "item\(count)" }
}

func make<T: Decodes>(_ t: T.Type, _ s: String) -> T? { T(text: s) }
func describe<T: Record>(_ x: T) -> String { "\(x.name):\(x.count)" }
func describeAll<T>(_ xs: [T]) -> [String] where T: Record { xs.map(describe) }

let a = Item()
let b = Item(text: "5")
print(a.count, b?.count ?? -1, Item(text: "x") == nil)
print(make(Item.self, "9")!.count, describe(a), describeAll([Item(count: 1), Item(count: 2)]))
let c = Item(text: "12")
print(c.map { $0.count * 2 } ?? 0)
