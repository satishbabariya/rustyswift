struct Inventory {
  enum Err: Error, Equatable { case unknown(String), insufficient(have: Int, want: Int) }
  private var stock: [String: Int] = [:]
  var total: Int { stock.values.reduce(0, +) }
  mutating func add(_ item: String, _ n: Int = 1) { stock[item, default: 0] += n }
  mutating func take(_ item: String, _ n: Int) throws(Err) -> Int {
    guard let have = stock[item] else { throw .unknown(item) }
    guard have >= n else { throw .insufficient(have: have, want: n) }
    stock[item] = have - n == 0 ? nil : have - n
    return have - n
  }
  subscript(item: String) -> Int { stock[item] ?? 0 }
}
var inv = Inventory(); inv.add("bolt", 10); inv.add("nut"); inv.add("nut", 4)
print(inv.total, inv["nut"], inv["gear"])
for (i, n) in [("bolt", 3), ("gear", 1), ("nut", 9), ("nut", 5)] {
  do { let left = try inv.take(i, n); print("took \(n) \(i), \(left) left") }
  catch .insufficient(let have, let want) { print("only \(have) of \(want) \(i)") }
  catch { print("error \(error)") }
}
print(inv.total, inv["nut"])
let r = Result { try inv.take("bolt", 100) }
switch r { case .success(let v): print(v); case .failure(let e): print("failed:", e == .insufficient(have: 7, want: 100)) }
