let f = { $0 + $1 }
let g: (Int) -> Int = { a, b in a }
let h = { (x: Int) -> String in x }
var counter = 0
let inc = { counter += 1 }
inc()
let k: () -> Void = { return 5 }
func take(_ f: (Int) -> Int) {}
take { $3 }
take(1)
let rec = { rec() }
