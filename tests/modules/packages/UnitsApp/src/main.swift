import Metric
import Imperial

print(Metric.convert(2), Imperial.convert(2))
let a: Metric.Length = Metric.Length(value: 3)
let b = Imperial.Length(value: 4)
print(a.describe(), b.describe())
print(Metric.unitName, Imperial.unitName)
// a global of each library, of different types
print(Int(Metric.scale) + 1, Imperial.scale.count)
Metric.counter = 3
Metric.counter += 1
print(Metric.counter, Imperial.counter)
func f() {
    let scale = 1
    print(scale, Metric.scale)
}
f()
// a library global passed `inout` beside a read of itself, under a local of the same name
func add(_ x: inout Int, _ y: Int) { x += y }
func g() {
    let counter = 0
    add(&Metric.counter, Metric.counter)
    print(Metric.counter, counter)
}
g()
