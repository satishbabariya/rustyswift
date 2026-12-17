/// `x` with exactly `places` digits after the point, rounded half away from zero.
public func fixed(_ x: Double, _ places: Int) -> String {
    var scale = 1.0
    for _ in 0..<places { scale *= 10 }
    let negative = x < 0
    let scaled = Int((abs(x) * scale).rounded())
    var s = String(scaled)
    if places > 0 {
        while s.count <= places { s = "0" + s }
        let cut = s.count - places
        s = String(s.prefix(cut)) + "." + String(s.suffix(places))
    }
    return (negative && scaled != 0 ? "-" : "") + s
}

/// Right-aligns `s` in a field of `width` characters.
public func field(_ s: String, _ width: Int) -> String {
    s.count >= width ? s : String(repeating: " ", count: width - s.count) + s
}
