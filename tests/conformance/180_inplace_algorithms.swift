// In-place array algorithms with inout parameters: reversing a range, rotating with three
// reversals, a Lomuto-style partition, insertion sort, and lexicographic next permutation.
func reverse(_ a: inout [Int], _ lo: Int, _ hi: Int) {
    var i = lo
    var j = hi
    while i < j {
        a.swapAt(i, j)
        i += 1
        j -= 1
    }
}

func rotate(_ a: inout [Int], by k: Int) {
    let n = a.count
    guard n > 0 else {
        return
    }
    let s = ((k % n) + n) % n
    reverse(&a, 0, n - 1)
    reverse(&a, 0, s - 1)
    reverse(&a, s, n - 1)
}

func partition(_ a: inout [Int], pivot: Int) -> Int {
    var store = 0
    for i in 0..<a.count where a[i] < pivot {
        a.swapAt(i, store)
        store += 1
    }
    return store
}

func insertionSort(_ a: inout [Int]) {
    for i in 1..<a.count {
        var j = i
        while j > 0 && a[j - 1] > a[j] {
            a.swapAt(j - 1, j)
            j -= 1
        }
    }
}

func nextPermutation(_ a: inout [Int]) -> Bool {
    var i = a.count - 2
    while i >= 0 && a[i] >= a[i + 1] {
        i -= 1
    }
    if i < 0 {
        return false
    }
    var j = a.count - 1
    while a[j] <= a[i] {
        j -= 1
    }
    a.swapAt(i, j)
    reverse(&a, i + 1, a.count - 1)
    return true
}

var xs = [1, 2, 3, 4, 5, 6, 7]
rotate(&xs, by: 3)
print(xs)
rotate(&xs, by: -3)
print(xs)
var ys = [9, 3, 7, 1, 8, 2]
let p = partition(&ys, pivot: 5)
print(p, ys)
insertionSort(&ys)
print(ys)
var perm = [1, 2, 3]
var all: [String] = []
repeat {
    all.append(perm.map { String($0) }.joined())
} while nextPermutation(&perm)
print(all, perm)
