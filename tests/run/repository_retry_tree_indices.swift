protocol Repository {
    associatedtype Item: Identifiable
    var items: [Item.ID: Item] { get set }
    mutating func save(_ item: Item)
}
extension Repository {
    mutating func save(_ item: Item) { items[item.id] = item }
    func find(_ id: Item.ID) -> Item? { items[id] }
    var count: Int { items.count }
}
struct User: Identifiable { let id: Int; var name: String }
struct UserRepo: Repository { var items: [Int: User] = [:] }
var repo = UserRepo()
repo.save(User(id: 1, name: "ann")); repo.save(User(id: 2, name: "bob")); repo.save(User(id: 1, name: "ann2"))
print(repo.count, repo.find(1)?.name ?? "-", repo.find(9)?.name ?? "-")

func retry<T>(_ times: Int, _ body: () throws -> T) rethrows -> T {
    var last: Error?
    for _ in 0..<times { do { return try body() } catch { last = error } }
    throw last!
}
enum NetErr: Error { case timeout }
var attempts = 0
let v = try? retry(3) { () throws -> Int in attempts += 1; if attempts < 3 { throw NetErr.timeout }; return 42 }
print(v as Any, attempts)

var handlers: [String: (Int) -> Int] = ["double": { $0 * 2 }, "square": { $0 * $0 }]
handlers["neg"] = { -$0 }
for k in handlers.keys.sorted() { print(k, handlers[k]!(5)) }
func swapMinMax(_ xs: inout [Int]) {
    guard let lo = xs.indices.min(by: { xs[$0] < xs[$1] }), let hi = xs.indices.max(by: { xs[$0] < xs[$1] }) else { return }
    xs.swapAt(lo, hi)
}
var arr = [3, 9, 1, 5]; swapMinMax(&arr); print(arr)
indirect enum Tree<T: Comparable> {
    case leaf, node(Tree, T, Tree)
    func inserting(_ v: T) -> Tree {
        switch self {
        case .leaf: return .node(.leaf, v, .leaf)
        case let .node(l, x, r): return v < x ? .node(l.inserting(v), x, r) : .node(l, x, r.inserting(v))
        }
    }
    var inorder: [T] { if case let .node(l, x, r) = self { return l.inorder + [x] + r.inorder }; return [] }
    var depth: Int { switch self { case .leaf: 0; case let .node(l, _, r): 1 + max(l.depth, r.depth) } }
}
let t = [5, 3, 8, 1, 4, 9].reduce(Tree<Int>.leaf) { $0.inserting($1) }
print(t.inorder, t.depth)
let pairs = zip(["a", "b", "c"], 1...).map { "\($0)\($1)" }
print(pairs, Array(stride(from: 10, to: 0, by: -3)))
let nested = [[1, 2], [3], []].flatMap { $0 }
print(nested, nested.lazy.filter { $0 % 2 == 1 }.map { $0 * 10 }.first ?? 0)
let ys = [3, 9, 1, 5]
let lo2 = ys.indices.min(by: { ys[$0] < ys[$1] })!
let s2 = ys.indices.sorted { ys[$0] > ys[$1] }
let f2 = ys.indices.filter { ys[$0] > 2 }
print(lo2, s2, f2, ys[0], ys[1...].min()!)
