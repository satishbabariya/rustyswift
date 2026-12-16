func findIndex(of target: Int, in values: borrowing [Int]) -> Int? {
    var i = 0
    while i < values.count {
        if values[i] == target {
            return i
        }
        i += 1
    }
    return nil
}

func label(for value: Int?) -> String {
    guard let v = value else {
        return "missing"
    }
    return "found at \(v)"
}

let nums = [4, 8, 15, 16, 23, 42]
print(label(for: findIndex(of: 15, in: nums)))
print(label(for: findIndex(of: 7, in: nums)))
let fallback = findIndex(of: 99, in: nums) ?? -1
print(fallback)
let maybe: Int? = 5
if let m = maybe, m > 3 {
    print("big \(m)")
}
print(maybe!)
