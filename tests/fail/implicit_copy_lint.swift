// flags: -D implicit-copy
// error: implicit copy of `xs`
// error: `xs` is used again later, so it is copied here
// error: copy xs
// error: the `implicit-copy` lint is on
func keep(_ v: [Int]) -> [[Int]] { [v] }
let xs = [1, 2]
let kept = keep(xs)
print(kept, xs)
