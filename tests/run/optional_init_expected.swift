// `Optional(x)` takes its payload type from the expected type
let y: Double? = Optional(2)
print(y ?? 0)
func half(_ v: Double?) -> Double { (v ?? 0) / 2 }
print(half(Optional(3)))
let z = Optional(5)
print(z.map { $0 * 2 } ?? 0)
