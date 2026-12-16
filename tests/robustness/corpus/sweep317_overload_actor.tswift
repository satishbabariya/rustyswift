actor Store {
    var items: [String] = []
    func add(_ x: String) { items.append(x) }
    func add(_ x: Int) { items.append(String(x)) }
    func count() -> Int { items.count }
}
let s = Store()
await s.add("a")
await s.add(2)
print(await s.count())
