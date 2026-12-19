// Rust macros called with Swift's freestanding-macro syntax (#427): `#name(args)` and
// `#path.name(args)` lower to a `MacCall` that rustc expands.
import std.fmt.Write

// vec!: Swift literals keep their types, so this is an `[Int]`
let v = #vec(10, 20, 30)
let w: [Int] = v + [40]
print(v, w.count, #std.vec(1.5, 2.5), #vec("a", "b").count)

// write!/writeln! to a String (through std.fmt.Write) and to stdout
var out = String()
_ = #writeln(&out, "{} + {} = {}", 1, 2, 1 + 2)
_ = #write(out, "[{:>6}]", "ab")
_ = #write(&out, "[{:<4}|{:^5}]", 7, true)
print(out)
#println("{:?} {:.3}", w, 3.14159)
#print("{}-{}\n", "no", "newline")

// named arguments are labels; a format string can name a Swift variable
let name = "Swift"
print(#format("{greeting}, {name}! {n:03}", greeting: "Hello", n: v.count))

// arguments are Swift expressions
struct Item {
    var title: String
    var qty: Int
}
let items = [Item(title: "pen", qty: 2), Item(title: "ink", qty: 5)]
print(#format("{} items, {} total, first {}", items.count, items.map { $0.qty }.reduce(0, +), items[0].title.uppercased()))

// matches! with a Swift pattern
let o: Int? = 5
enum Shape {
    case circle(Double)
    case square(Double)
}
let s = Shape.circle(2)
print(#matches(o, case .some(1...9)), #matches(o, case nil), #matches(s, case .circle), #matches(s, case .square(_)))
let word = "hello"
print(#matches(word, case "hello"), #matches(word, case "bye"))

// assert!, assert_eq!, assert_ne!, debug_assert!
#assert(v.count == 3, "three elements, got {}", v.count)
#assert_eq(v[0] + v[1], 30)
#assert_ne(name, "Rust")
#debug_assert(!items.isEmpty)

// compile-time macros
print(#concat("a", 1, "b", 2.5, true), #stringify(answer), !#env("PATH").is_empty())
print(#option_env("RUSTYSWIFT_SURELY_UNSET_VARIABLE") == nil)
let text = #include_str("rust_macros.txt")
print(text.count, text.trim_end())

// nested macros, and a macro's result used as a Swift value
let lens = #vec(#format("{}", 1).count, #format("{}", 100).count)
print(lens, #vec(1, 2, 3).count)

// Swift's own forms
func where_(_ x: Int) -> String { "\(#function) \(x)" }
print(#line, where_(1), #fileID)
