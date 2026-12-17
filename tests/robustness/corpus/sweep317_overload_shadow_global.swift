var total = 0
func add(_ x: Int) { total += x }
func add(_ x: [Int]) { for v in x { add(v) } }
func run() {
    let add = { (n: Int) in total += n * 100 }
    add(1)
}
add(1); add([2, 3]); run()
print(total)
