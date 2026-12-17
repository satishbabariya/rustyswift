// Text transformations: run-length encoding and decoding, palindromes ignoring case and
// punctuation, title case, word reversal, vowel counting over non-ASCII text.
func rle(_ s: String) -> String {
    var out = ""
    var prev: Character? = nil
    var run = 0
    for ch in s {
        if ch == prev {
            run += 1
        } else {
            if let p = prev {
                out += "\(run)\(p)"
            }
            prev = ch
            run = 1
        }
    }
    if let p = prev {
        out += "\(run)\(p)"
    }
    return out
}

func unrle(_ s: String) -> String {
    var out = ""
    var n = 0
    for ch in s {
        if let d = ch.wholeNumberValue, ch.isASCII {
            n = n * 10 + d
        } else {
            out += String(repeating: String(ch), count: n)
            n = 0
        }
    }
    return out
}

func isPalindrome(_ s: String) -> Bool {
    let cleaned = s.lowercased().filter { $0.isLetter || $0.isNumber }
    return cleaned == String(cleaned.reversed())
}

func titleCase(_ s: String) -> String {
    s.split(separator: " ").map { w in
        w.prefix(1).uppercased() + w.dropFirst().lowercased()
    }.joined(separator: " ")
}

let encoded = rle("aaabccddddd🎉🎉é")
print(encoded, unrle(encoded))
print(unrle("12x3y"), rle(""), rle("z"))
for p in ["A man, a plan, a canal: Panama!", "Was it a car or a cat I saw?", "rustyswift", "Ésope reste ici et se repose"] {
    print(isPalindrome(p), terminator: " ")
}
print()
print(titleCase("hello wORLD from ÉCOLE"))
print("one two three".split(separator: " ").reversed().joined(separator: " "))
let vowels: Set<Character> = ["a", "e", "i", "o", "u", "é", "ü"]
let text = "Über die Brücke, née Zoé"
print(text.lowercased().filter { vowels.contains($0) }.count)
print(String(text.lowercased().filter { vowels.contains($0) }))
