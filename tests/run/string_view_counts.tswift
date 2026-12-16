// `s.utf8.count`, `s.utf16.count` and `s.unicodeScalars.count` count in place (#315).
var s = "héllo 👋🏽"
print(s.utf8.count, s.utf16.count, s.unicodeScalars.count, s.count)
s += "!"
let t = s
print(t.utf8.count, "abc".utf8.count)
struct W { var text = "x" }
let w = W()
print(w.text.utf8.count)
