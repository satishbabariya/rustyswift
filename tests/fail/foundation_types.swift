// error: `Date` is Foundation, which rustyswift does not include
// error: `CharacterSet` is Foundation, which rustyswift does not include
let d = Date()
let n = "Ab".unicodeScalars.filter { CharacterSet.uppercaseLetters.contains($0) }.count
print(d, n)
