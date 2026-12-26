// library-management style: protocols w/ default impls, enums w/ methods, optional chaining, nested types
struct Library {
    struct Book: Identifiable, Hashable { let id: Int; let title: String; let author: String; var year: Int }
    enum Status: Equatable { case available, borrowed(by: String, due: Int), lost }
    final class Member { let name: String; var borrowed: [Int] = []; weak var referrer: Member?
        init(name: String, referrer: Member? = nil) { self.name = name; self.referrer = referrer } }
    private(set) var books: [Int: Book] = [:]
    private(set) var status: [Int: Status] = [:]
    var members: [String: Member] = [:]
    mutating func add(_ b: Book) { books[b.id] = b; status[b.id] = .available }
    mutating func borrow(_ id: Int, by name: String, today: Int) -> Bool {
        guard case .available? = status[id], let m = members[name] else { return false }
        status[id] = .borrowed(by: name, due: today + 14); m.borrowed.append(id); return true
    }
    func overdue(today: Int) -> [String] {
        status.compactMap { id, s -> String? in
            if case let .borrowed(who, due) = s, due < today { return "\(books[id]!.title) (\(who))" }
            return nil
        }.sorted()
    }
}
var lib = Library()
for (i, t) in ["Dune", "Emma", "Ulysses", "Beloved"].enumerated() { lib.add(.init(id: i, title: t, author: "A\(i)", year: 1900 + i * 30)) }
let ann = Library.Member(name: "ann"); lib.members["ann"] = ann
lib.members["bob"] = Library.Member(name: "bob", referrer: ann)
print(lib.borrow(0, by: "ann", today: 1), lib.borrow(0, by: "bob", today: 2), lib.borrow(2, by: "bob", today: 10), lib.borrow(3, by: "zed", today: 1))
print(lib.overdue(today: 20))
print(lib.members["bob"]?.referrer?.name ?? "none", lib.members["ann"]?.referrer?.name ?? "none", lib.members["bob"]?.borrowed.count ?? 0)
print(lib.books.values.sorted { $0.year > $1.year }.map(\.title), lib.status[1] == .available)
if case .borrowed(let who, _)? = lib.status[2] { print("2 by", who) }
let byDecade = Dictionary(grouping: lib.books.values) { $0.year / 50 * 50 }.mapValues { $0.map(\.title).sorted() }
for k in byDecade.keys.sorted() { print(k, byDecade[k]!) }
final class M2 { var xs: [Int] = [1, 2] }
struct S { var ys: [Int] = [3] }
let d: [String: M2] = ["a": M2()]
let o: M2? = M2()
let s: S? = S()
print(o?.xs.count ?? 0)
print(s?.ys.count ?? 0)
print(d["a"]?.xs.count ?? 0)
print(d["a"]?.xs.first ?? 0)
