// Members of a local initialized from a labeled tuple literal have their element types (#341).
var t = (a: "t", b: "u")
t.a += t.b
t.a += "!"
var p = (name: "x", tags: [1], score: 2.5)
p.name += p.name
p.tags += [2]
p.tags += p.tags
p.score *= 2
print(t.a, t.a.count, t.a == "tu!", p.name.uppercased(), p.tags, p.score)
let sums = p.tags.map { $0 + p.tags.count }
let longer = [t.a, "longest"].filter { $0.count > p.name.count }
print(sums, longer, "\(t.b)-\(p.score)")
func f() -> String {
    var pair = (left: "l", right: "r")
    pair.left += pair.right
    return pair.left + pair.1
}
print(f())
