let nums = [5, 3, 9, 1]
print(zip(nums, nums.dropFirst()).map { $0 - $1 })
func sub(_ a: Int, _ b: Int) -> Int { a - b }
print(zip(nums, nums.dropFirst()).map(sub))
let names = ["a", "b"]
print(zip(nums, nums.dropFirst()).filter(<).count)
print(zip(names, names).map(+))
let ps = [("x","y"),("z","w")]
print(ps.map { $0 + $1 })
print(ps.map(+))
print(names.reduce("", +))
