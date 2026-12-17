func f(_ x: Int) -> Int { x }
func f(_ x: String) -> Int { 0 }
let g: (Int) -> Int = f
print(g(1))
