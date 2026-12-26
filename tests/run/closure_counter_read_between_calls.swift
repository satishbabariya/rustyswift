func f() {
 var counter = 0
 let inc = { counter += 1; return counter }
 _ = inc(); print(counter, inc())
}
f()
var c2 = 0
let inc2 = { c2 += 1 }
inc2(); print(c2); inc2(); print(c2)
func tally(_ xs: [Int]) -> (Int, [Int]) {
    var sum = 0
    var seen: [Int] = []
    let take = { (x: Int) in sum += x; seen.append(sum) }
    for x in xs { take(x); if sum > 5 { print("over at", x, seen) } }
    return (sum, seen)
}
print(tally([1, 4, 2, 3]))
