// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).

// subscripts dispatch like methods: overrides, `super[i]`, inherited subscripts
class Row {
    var cells: [Int]
    init(_ cells: [Int]) { self.cells = cells }
    subscript(i: Int) -> Int {
        get { cells[i] }
        set { cells[i] = newValue }
    }
    subscript(from a: Int, to b: Int) -> [Int] { Array(cells[a..<b]) }
    func total() -> Int {
        var t = 0
        for i in 0..<cells.count { t += self[i] }
        return t
    }
}

class Scaled: Row {
    let factor: Int
    init(_ cells: [Int], factor: Int) {
        self.factor = factor
        super.init(cells)
    }
    override subscript(i: Int) -> Int {
        get { super[i] * factor }
        set { super[i] = newValue / factor }
    }
}

class Labeled: Scaled {
    func show(_ i: Int) -> String { "#\(i) = \(self[i])" }
}

let r: Row = Scaled([1, 2, 3], factor: 10)
print(r[1], r.total(), r[from: 0, to: 2])
r[2] = 50
print(r.cells)

let l = Labeled([4, 5], factor: 2)
l[0] += 1
print(l.show(0), l.cells, l[from: 1, to: 2])
