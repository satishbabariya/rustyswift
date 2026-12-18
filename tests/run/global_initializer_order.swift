func initial() -> Int { print("initial"); return 1 }
var n = initial()
let callbacks: [() -> Int] = [{ n }]
print("end")
