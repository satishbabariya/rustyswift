// A string literal passed to a Rust `str` method that takes a pattern or a `&str` is a `&str`,
// so it needs no `borrow` (#427); a one-character literal is a `char` for `trim_matches`.
let csv = "a,b,,c"
print(csv.split(",").map { String($0) })
let line = "key = value"
print(line.split_once(" = ")!, line.find("="), line.rfind("e"), line.starts_with("key"), line.ends_with("x"))
print(line.replace("value", "42"), line.replacen("e", "E", 1))
print("--x--".trim_matches("-"), "--x".trim_start_matches("-"), "x--".trim_end_matches("-"))
print(line.strip_prefix("key")!, line.matches("e").count(), "a\nb".split_terminator("\n").count())
var names: [String] = []
names.append("a")
print(names, "a,b".split(separator: ","), "a-b".replacing("-", with: "+"))
let sep = ","
print(csv.split(borrow sep).map { String($0) })
// on a `&str` the lowering does not type
let raw = "  x=1; y=22 \n"
print(raw.trim().split("; ").map { String($0) }, raw.trim().rfind("y"))
// a program's own method of that name on String keeps taking a String
extension String {
    func find(_ s: String) -> Int { s.count }
}
print("abc".find("xy"))
