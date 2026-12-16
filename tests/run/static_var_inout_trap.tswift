// trap: Simultaneous accesses to Config.count, but modification requires exclusive access
// A `static var` passed `inout` and read during the call traps, like a global (#241).
struct Config {
    static var count = 1
}
func add(_ x: inout Int) {
    x += Config.count
}
var local = 0
add(&local)
print(local)
add(&Config.count)
