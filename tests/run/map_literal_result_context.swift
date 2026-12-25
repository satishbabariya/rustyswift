let x: [Character] = (0..<3).map { $0 == 1 ? "#" : "." }
print(String(x))
let y = String((0..<3).map { _ -> Character in "x" })
print(y)
let ds: [Double] = [1, 2, 3].map { _ in 0 }
let fs: [Float] = (0..<2).map { $0 > 0 ? 1 : 2 }
let cs: [Character] = "abc".map { $0 == "b" ? "B" : "-" }
let strs = (0..<2).map { _ in "ab" }
print(ds, fs, cs, String(cs), strs, String("hey".map { $0 == "e" ? "3" : $0 }))
let row = String((0..<4).map { $0 % 2 == 0 ? "█" : "░" })
print(row, row.count)
