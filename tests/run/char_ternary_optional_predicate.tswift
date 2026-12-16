// a string literal next to a Character branch is a Character (#209)
let xs = [0, 2, 0]
let s = String(xs.map { $0 == 0 ? "." : Character("\($0)") })
print(s)
let w = "a,b c!"
print(String(w.map { $0.isLetter ? $0 : " " }))
print(String(w.map { $0 == "," ? "-" : $0 }))
let c: Character = "z"
let flag = true
let picked = flag ? "y" : c
let chars: [Character] = [picked, c]
print(String(chars))
let both = flag ? "yes" : "no"
print(both + "!")

// a predicate over optional elements (#217)
let ys: [Int?] = [1, nil]
print(ys.contains { $0 == nil })
print(ys.contains { (v: Int?) in v == nil })
print(ys.firstIndex { $0 == nil } ?? -1)
print(ys.contains(nil), ys.contains(1), ys.contains(3))
let names: [String?] = ["a", nil, "c"]
print(names.contains { $0 == "c" }, names.allSatisfy { $0 != nil })
let board: [[Character?]] = [["x", nil], ["o", "x"]]
print(board.contains { row in row.contains { $0 == nil } })
