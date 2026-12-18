let words = ["pear", "fig", "apple", "kiwi"]
print(words.lazy.map { $0.uppercased() }.joined(separator: "|"))
print(words.lazy.filter { $0.count > 3 }.sorted())
print((1...10).lazy.map { $0 * $0 }.filter { $0 % 2 == 0 }.max()!)
for (i, w) in words.lazy.map({ $0.count }).enumerated() { print(i, w) }
