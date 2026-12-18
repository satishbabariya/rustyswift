import Metric
import Imperial

print(Metric.convert(2), Imperial.convert(2))
let a: Metric.Length = Metric.Length(value: 3)
let b = Imperial.Length(value: 4)
print(a.describe(), b.describe())
print(Metric.unitName, Imperial.unitName)
// a global of each library, of different types
print(Int(Metric.scale) + 1, Imperial.scale.count)
