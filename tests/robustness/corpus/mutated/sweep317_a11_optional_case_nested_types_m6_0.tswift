struct Lexer {
    enum Tok { case word(String), space }
    var toks: [Tok] = [.word("a"), .space]
    func at(_ i: Int?) -> Tok? { i < toks.count ? toks[i] : nil }
}
let l = Lexer()
for i in 0..<3 {
    switch l.at(i) {
    case .word(let w): print("word", w)
    case .space: print("space")
    case .none: print("none")
    }
}
