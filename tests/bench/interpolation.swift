// string interpolation: format many lines of mixed values (Int, Double, String, Bool, an
// optional, a struct with a description) into a growing report.
struct Point: CustomStringConvertible {
    var x: Int
    var y: Int
    var description: String { "(\(x), \(y))" }
}

var report = ""
var lines = 0
var bytes = 0
for i in 0..<600_000 {
    let p = Point(x: i % 97, y: i % 89)
    let ratio = Double(i % 1000) / 8
    let label = i % 3 == 0 ? "fizz" : "buzz"
    let maybe: Int? = i % 5 == 0 ? nil : i
    let line = "#\(i) \(label) at \(p) ratio=\(ratio) even=\(i % 2 == 0) value=\(maybe ?? -1)\n"
    bytes += line.utf8.count
    report += line
    lines += 1
    if report.utf8.count > 1 << 16 {
        report = ""
    }
}
print("lines: \(lines), bytes: \(bytes), tail: \(report.utf8.count)")
