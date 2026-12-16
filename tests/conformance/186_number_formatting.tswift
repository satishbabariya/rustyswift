// Number formatting without Foundation: thousands separators, fixed-point rendering of Doubles
// by scaling and rounding, percentages, and dot leaders with right-aligned values.
func grouped(_ n: Int) -> String {
    let digits = String(abs(n))
    var out = ""
    for (i, c) in digits.enumerated() {
        if i > 0 && (digits.count - i) % 3 == 0 {
            out += ","
        }
        out.append(c)
    }
    return (n < 0 ? "-" : "") + out
}

func fixed(_ x: Double, _ places: Int) -> String {
    var scale = 1
    for _ in 0..<places {
        scale *= 10
    }
    let scaled = Int((abs(x) * Double(scale)).rounded())
    let whole = scaled / scale
    var frac = String(scaled % scale)
    while frac.count < places {
        frac = "0" + frac
    }
    return (x < 0 ? "-" : "") + grouped(whole) + (places > 0 ? "." + frac : "")
}

print(grouped(0), grouped(999), grouped(1000), grouped(1234567), grouped(-98765))
print(fixed(3.14159, 2), fixed(2.5, 0), fixed(-0.125, 2), fixed(1234.5, 1), fixed(0.07, 3))
let rows: [(String, Double)] = [("alpha", 0.5), ("beta", 0.1234), ("gamma", 1.0)]
for (name, share) in rows {
    let pct = fixed(share * 100, 1) + "%"
    print(name + String(repeating: ".", count: 8 - name.count) + String(repeating: " ", count: 7 - pct.count) + pct)
}
