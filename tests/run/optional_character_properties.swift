// `Character` properties through optional chaining, compared with a literal (`c?.isNumber ==
// true`) or bound to a variable, and its optional-valued properties.
let cs: [Character] = ["1", "a", " ", "F"]
func peek(_ i: Int) -> Character? { i < cs.count ? cs[i] : nil }
let c: Character? = "7"
print(c?.isNumber == true, peek(0)?.isNumber == true, peek(1)?.isNumber == true, peek(9)?.isNumber == false)
print(peek(1)?.isLetter != true, cs.first?.isNumber == true, peek(2)?.isWhitespace == true)
let n = c?.isNumber
print(n == true, n as Any)
print(peek(3)?.hexDigitValue ?? -1, peek(0)?.wholeNumberValue.map { $0 * 10 } ?? 0, peek(1)?.asciiValue ?? 0)
print(peek(3)?.isUppercase == true, peek(1)?.isLowercase == true, peek(9)?.isLetter ?? false)
