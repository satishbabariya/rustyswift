// `import std.<module>` brings a std module's items into the file's scope; `import
// std.<module>.<Item>` brings one item; Swift core names still win (#427).
import std.collections
import std.io.Read
import std.cmp
import std.mem
import std.iter
import std.fmt
import std.time.Duration

var stock = BTreeMap<String, Int>()
stock.insert("pear", 3)
stock.insert("apple", 5)
for (fruit, n) in stock.iter() {
    print(fruit, n)
}
var q = VecDeque<Int>.new()
q.push_back(1)
q.push_front(0)
print(q.len(), q.pop_front()!)
var seen = BTreeSet<Int>.new()
seen.insert(3)
seen.insert(1)
print(seen.iter().next()!)

// core names win over `std::cmp::max`, `std::mem::swap`, `std::iter::zip`, `std::fmt::Result`
var a = 1
var b = 2
swap(&a, &b)
print(max(a, b, 7), min(a, b), zip([1, 2], ["x", "y"]).count, a, b)
enum Oops: Error { case bad }
let r: Result<Int, Oops> = .success(4)
print(r)
func fails() throws -> Int { throw Oops.bad }
do {
    _ = try fails()
} catch {
    print("caught", error)
}
// the std items stay reachable by path
print(std.cmp.max(3, 9), std.mem.replace(&a, 10), a)

// a trait import makes its methods callable
func readAll(_ path: String) throws -> String {
    var f = try std.fs.File.open(path)
    var s = ""
    _ = try f.read_to_string(&s)
    return s
}
print((try? readAll("/no/such/file")) == nil)
print(Duration.from_millis(1500).as_secs())
