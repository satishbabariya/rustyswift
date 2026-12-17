// spectral-norm: repeated matrix-vector products over [Double] with a closure-free inner loop
// (Benchmarks Game).
func a(_ i: Int, _ j: Int) -> Double {
    1.0 / Double((i + j) * (i + j + 1) / 2 + i + 1)
}

func multiplyAv(_ v: borrowing [Double], _ out: inout [Double]) {
    let n = v.count
    for i in 0..<n {
        var sum = 0.0
        for j in 0..<n {
            sum += a(i, j) * v[j]
        }
        out[i] = sum
    }
}

func multiplyAtv(_ v: borrowing [Double], _ out: inout [Double]) {
    let n = v.count
    for i in 0..<n {
        var sum = 0.0
        for j in 0..<n {
            sum += a(j, i) * v[j]
        }
        out[i] = sum
    }
}

func multiplyAtAv(_ v: borrowing [Double], _ out: inout [Double], _ tmp: inout [Double]) {
    multiplyAv(v, &tmp)
    multiplyAtv(tmp, &out)
}

let n = 3000
var u = [Double](repeating: 1.0, count: n)
var v = [Double](repeating: 0.0, count: n)
var tmp = [Double](repeating: 0.0, count: n)
for _ in 0..<10 {
    multiplyAtAv(u, &v, &tmp)
    multiplyAtAv(v, &u, &tmp)
}
var vBv = 0.0
var vv = 0.0
for i in 0..<n {
    vBv += u[i] * v[i]
    vv += v[i] * v[i]
}
print(Int(((vBv / vv).squareRoot() * 1e9).rounded()))
