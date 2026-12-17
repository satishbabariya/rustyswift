// trap: Simultaneous accesses to total, but modification requires exclusive access
// A global passed `inout` is held for the whole call: reading it inside the call is an
// overlapping access, which traps as in Swift.

var total = 1

func addTotal(_ x: inout Int) {
    x += total
}

var other = 1
addTotal(&other)
print(other)
addTotal(&total)
print("unreachable")
