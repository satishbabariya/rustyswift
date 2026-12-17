// Text processing: word counts, palindromes, capitalization, run-length encoding.
func isPalindrome(_ s: String) -> Bool {
    let chars = s.lowercased().filter { $0.isLetter }
    return chars == String(chars.reversed())
}

func capitalize(_ s: String) -> String {
    guard let f = s.first else { return s }
    return f.uppercased() + s.dropFirst()
}

func rle(_ s: String) -> String {
    var out = ""
    var prev: Character? = nil
    var run = 0
    for c in s {
        if c == prev {
            run += 1
        } else {
            if let p = prev {
                out += "\(run)\(p)"
            }
            prev = c
            run = 1
        }
    }
    if let p = prev {
        out += "\(run)\(p)"
    }
    return out
}

// Ownership: Swift copies here; rustyswift moves, so the program says `copy` (valid Swift 5.9+ on locals).
func run() {
    let sentence = "The rain in Spain stays mainly in the plain"
    let words = sentence.split(separator: " ").map { String($0) }
    print(words.count)
    var freq: [String: Int] = [:]
    for w in copy words {
        freq[w.lowercased(), default: 0] += 1
    }
    print(freq.filter { $0.value > 1 }.keys.sorted())
    print(words.filter { $0.contains("ain") })
    print(isPalindrome("A man, a plan, a canal: Panama"), isPalindrome("hello"))
    print(words.map { capitalize($0) }.joined(separator: " "))
    print(rle("aaabccddddd"))

    let csv = "name,age\nann,31\nbob,27"
    for line in csv.split(separator: "\n").dropFirst() {
        let f = line.split(separator: ",")
        print("\(f[0]) is \(f[1])")
    }
    print(sentence.filter { $0 == "a" }.count)
}

run()
