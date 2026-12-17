// A range of byte offsets (`usize`, as `find` returns them) slices a String by bytes; a range of
// `Int` still counts characters (#445)
let line = "INFO http GET /users"
let at = line.find("http").unwrap() + 4
print(line[at...])
let sp = line.find(" ").unwrap()
print(line[..<sp], "|", line[sp + 1 ..< at], "|", line[...sp])
let word = "héllo wörld"
let w = word.find("w").unwrap()
print(word[w...], word[..<w].count)
var s = "abc"
print(s[1...], s[0..<2])
