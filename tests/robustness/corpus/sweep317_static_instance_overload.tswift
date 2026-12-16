struct Temp {
    var c: Double
    static func from(_ f: Double) -> Temp { Temp(c: (f - 32) / 1.8) }
    static func from(_ k: Int) -> Temp { Temp(c: Double(k) - 273) }
    func from(_ d: Double) -> Temp { Temp(c: c + d) }
}
print(Temp.from(212.0).c, Temp.from(273).c, Temp(c: 1).from(2.0).c)
