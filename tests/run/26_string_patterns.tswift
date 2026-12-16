func kind(_ c: Character) -> String {
    switch c {
    case "a", "e", "i", "o", "u": return "vowel"
    case "0"..."9": return "digit"
    default: return "other"
    }
}
func op(_ s: String) -> Int {
    switch s {
    case "+": return 1
    case "-": return -1
    case "a"..."m": return 10
    default: return 0
    }
}
print(kind("e"), kind("x"), kind("7"), op("-"), op("+"), op("dog"), op("zebra"))
let word = "caf\u{E9}"
switch word {
case "cafe\u{301}": print("canonically equal")
default: print("different")
}
print(word)
let pair = ("x", 3)
switch pair {
case ("x", let n) where n > 2: print("x big", n)
case ("x", _): print("x")
default: print("none")
}
let cmd = "stop"
if case "stop" = cmd { print("stopping") }
let tokens = ["a", "+", "b", "+"]
var plus = 0
for case "+" in tokens { plus += 1 }
print(plus)
func check(_ s: String) -> Bool {
    guard case "ok" = s else { return false }
    return true
}
print(check("ok"), check("no"))
