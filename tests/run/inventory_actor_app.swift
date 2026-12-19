actor Inventory {
    private var stock: [String: Int] = [:]
    private(set) var log: [String] = []
    func add(_ item: String, _ n: Int) { stock[item, default: 0] += n; log.append("+\(n) \(item)") }
    func take(_ item: String, _ n: Int) throws -> Int {
        guard let have = stock[item], have >= n else { throw InvError.short(item, stock[item] ?? 0) }
        stock[item] = have - n
        log.append("-\(n) \(item)")
        return have - n
    }
    var total: Int { stock.values.reduce(0, +) }
}
enum InvError: Error { case short(String, Int) }
func fetchPrice(_ item: String) async -> Double {
    try? await Task.sleep(nanoseconds: 1_000)
    return Double(item.count) * 1.5
}
func run() async {
    let inv = Inventory()
    await inv.add("apple", 10)
    await inv.add("pear", 3)
    do {
        let left = try await inv.take("apple", 4)
        print("apples left", left)
        _ = try await inv.take("pear", 5)
    } catch InvError.short(let item, let have) {
        print("short on \(item): have \(have)")
    } catch { print(error) }
    let prices = await withTaskGroup(of: (String, Double).self) { group in
        for item in ["apple", "pear", "kiwi"] {
            group.addTask { (item, await fetchPrice(item)) }
        }
        var out: [String: Double] = [:]
        for await (k, v) in group { out[k] = v }
        return out
    }
    print(prices.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" })
    async let a = fetchPrice("x")
    async let b = fetchPrice("yy")
    print(await a + b)
    print(await inv.total, await inv.log)
}
await run()
