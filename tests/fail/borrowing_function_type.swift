// error: `borrowing` in function types is not supported in rustyswift
func pick(_ xs: [Int], _ better: (borrowing Int, borrowing Int) -> Bool) -> Int { xs[0] }
print(pick([1], { $0 < $1 }))
