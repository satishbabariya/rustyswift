// Character properties and conversions.
let text = "Hello, World 42!"
var letters = 0
var digits = 0
var upper = 0
var spaces = 0
for c in text {
    if c.isLetter { letters += 1 }
    if c.isNumber { digits += 1 }
    if c.isUppercase { upper += 1 }
    if c == " " { spaces += 1 }
}
print(letters, digits, upper, spaces)
let ch: Character = "7"
print(ch.wholeNumberValue!)
print(Character("A").asciiValue!)
let a: Character = "a"
print(a < "b")
var codes: [UInt8] = []
for c in "abc" {
    codes.append(c.asciiValue!)
}
print(codes)
let shifted = "abc".map { Character(UnicodeScalar($0.asciiValue! + 1)) }
print(String(shifted))
print(Character("x").isLetter, Character("?").isPunctuation)
print(String(ch) + "!")
