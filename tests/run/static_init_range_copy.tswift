// #174: a static initialized through a user-written init is lazy, not a Rust const
struct Flags {
    let rawValue: Int
    init(rawValue: Int) { self.rawValue = rawValue }
    static let read = Flags(rawValue: 1)
    static let write = Flags(rawValue: 2)
    static let both = Flags(rawValue: read.rawValue | write.rawValue)
}
struct Point {
    var x: Int
    static let origin = Point(x: 0)
}
struct Celsius {
    var degrees: Double
    init(_ d: Double) { degrees = d }
    init(fahrenheit f: Double) { degrees = (f - 32) / 1.8 }
    static let boiling = Celsius(100)
    static let body = Celsius(fahrenheit: 98.6)
}
enum Color: Int {
    case red = 1, green
    static let fav = Color(rawValue: 2)
}
print(Flags.read.rawValue, Flags.write.rawValue, Flags.both.rawValue, Point.origin.x)
print(Celsius.boiling.degrees, Int(Celsius.body.degrees), Color.fav! == .green)

// #175: a range is copied, not consumed, by subscripts and `for`
var xs = [1, 2, 3, 4]
let r = 0..<2
_ = xs[r]
print(xs[r], xs[r].count, r)
for i in r { print(i, terminator: " ") }
print(r)
let cr = 1...2
for i in cr { xs[i] += 10 }
print(xs[cr], cr, r.contains(1))
xs[r] = [9, 9]
print(xs, r.count)
