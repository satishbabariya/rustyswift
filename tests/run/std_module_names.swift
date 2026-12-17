// `import std.fs` makes the module's own name usable: `fs.read_to_string(p)`, `fs.File` (#427).
// Methods of a std type that is not a core one keep their Rust names (`BTreeMap.remove`,
// `values`, `keys`), a stored property's type comes from `BTreeMap<K, V>()`, and `count()` on a
// Rust iterator is Rust's.
import std.fs
import std.env
import std.sync.mpsc
import std.collections

let missing = fs.read_to_string("/no/such/file")
print(missing.is_err())
let f: fs.File? = fs.File.open("/no/such/file").ok()
print(f == nil)
print(env.args().count() >= 1)
let (tx, rx) = mpsc.channel()
tx.send(3).unwrap()
print(rx.recv().unwrap())

struct Index {
    var byName = BTreeMap<String, Int>()
    var hits = HashMap<String, Int>()
    var recent = VecDeque<String>()

    mutating func add(_ name: String, _ n: Int) {
        byName.insert(name.clone(), n)
        recent.push_back(name)
    }

    mutating func drop(_ name: String) -> Bool {
        byName.remove(borrow name) != nil
    }
}

var ix = Index()
ix.add("b", 2)
ix.add("a", 1)
ix.add("c", 3)
print(ix.drop("b"), ix.drop("zz"))
let keys: [String] = ix.byName.keys().map { String($0) }
print(keys)
let total: Int = ix.byName.values().sum()
print(total, ix.recent.contains(borrow "a"), ix.recent.len())

// Swift's algorithms on a Rust iterator return Arrays, whose `count` is Swift's, also when the
// program has a stored property named `count`
struct Tally {
    var count = 0
}
let line = "one two  three"
let words = line.split_whitespace().map { String($0) }
print(words.count, Tally().count)
let groups = [[1, 2], [3]]
let flat = groups.flatMap { $0 }
print(flat.filter { $0 > 1 }.count)

// `drop(x)` without a program function of that name is Rust's: it ends a value early
let (tx2, rx2) = mpsc.channel()
tx2.send(1).unwrap()
drop(tx2)
var got: [Int] = []
for v in rx2.iter() {
    got.append(v)
}
print(got)

// `expect("…")` on a Rust Option or Result takes the message as `&str`
print(fs.read_to_string("/no/such/file").err().expect("an error").kind())
