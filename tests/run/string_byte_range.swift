// `s[bytes: r]` slices a String by byte offsets (`UInt`, as `find` returns them); an integer
// range without the label always counts characters (#445, #440)
let line = "INFO http GET /users"
let at = line.find("http").unwrap() + 4
print(line[bytes: at...])
let sp = line.find(" ").unwrap()
print(line[bytes: ..<sp], "|", line[bytes: sp + 1 ..< at], "|", line[bytes: ...sp])
let word = "héllo wörld"
let w = word.find("w").unwrap()
print(word[bytes: w...], word[bytes: ..<w].count)
var s = "abc"
print(s[1...], s[0..<2], s[bytes: 1..<3])
print(word[1...4], word[bytes: 1..<3])
