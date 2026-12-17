// Pascal's triangle with centered rows.
func pascal(_ n: Int) -> [[Int]] {
    var rows: [[Int]] = [[1]]
    for i in 1..<n {
        let prev = rows[i - 1]
        var row = [1]
        for j in 1..<i {
            row.append(prev[j - 1] + prev[j])
        }
        row.append(1)
        rows.append(row)
    }
    return rows
}

let tri = pascal(7)
print(tri[6].reduce(0) { $0 + $1 })
for row in tri {
    let line = row.map { String($0) }.joined(separator: " ")
    print(String(repeating: " ", count: 7 - row.count) + line)
}
