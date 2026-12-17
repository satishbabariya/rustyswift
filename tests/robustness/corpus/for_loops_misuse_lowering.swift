// for_loops_misuse.swift with every line that has a syntax error removed, so the rest reaches the lowering
for i in 5 { print(i) }
for (a, b) in [1, 2] { print(a, b) }
for i in 0..<10 where i { print(i) }
for _ in [Int]() {}
for i in stride(from: 0, to: 10, by: 0) { print(i) }
repeat { } while 1
while let x = 1 { }
