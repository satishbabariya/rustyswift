struct Tag { let name: String; init(_ name: String) { self.name = name } }
let nums = [1, 2, 3]
let strs = nums.map(String.init)
print(strs.joined(separator: ","))
let tags = ["a", "b"].map(Tag.init)
print(tags.map { $0.name })
let back = ["4", "x", "6"].compactMap(Int.init)
print(back)
func apply(_ f: (inout Int) -> Void) -> Int { var x = 1; f(&x); return x }
print(apply { $0 += 41 })
protocol Identifiable { var id: Int { get } }
struct U: Identifiable { let id: Int }
func ids<T: Identifiable>(_ xs: [T]) -> [Int] { xs.map { $0.id } }
print(ids([U(id: 3), U(id: 4)]))
