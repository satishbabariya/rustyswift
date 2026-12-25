let lines = ["  a", "b", "   c d"]
print(lines.map { $0.trimmingPrefix(while: { $0 == " " }) })
print(lines.map { $0.trimmingPrefix { $0.isWhitespace } })
var s = "xxhey"; s.trimPrefix(while: { $0 == "x" }); print(s)
print([0, 0, 1, 0, 2].trimmingPrefix(while: { $0 == 0 }))
let sub = "--opt".split(separator: " ")[0]
print(sub.trimmingPrefix(while: { $0 == "-" }))
