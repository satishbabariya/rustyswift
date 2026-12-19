import Gauges

Gauge.fill()
Gauge.level += 5
print(Gauge.level, Gauge.$level)
Gauge.fill()
print(Gauge.level)
var t = Tank()
t.depth += 20
print(t.depth, t.$depth)
func local() -> Int {
    @Clamped(1...3) var n = 0
    n += 1
    return n
}
print(local())
dial += 20
print(dial, $dial)
