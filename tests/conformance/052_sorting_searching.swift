// Classic sorting algorithms and binary search.
func binarySearch(_ xs: [Int], _ target: Int) -> Int? {
    var lo = 0, hi = xs.count - 1
    while lo <= hi {
        let mid = lo + (hi - lo) / 2
        if xs[mid] == target { return mid }
        if xs[mid] < target {
            lo = mid + 1
        } else {
            hi = mid - 1
        }
    }
    return nil
}

func insertionSort(_ input: [Int]) -> [Int] {
    var a = input
    for i in 1..<a.count {
        let key = a[i]
        var j = i - 1
        while j >= 0 && a[j] > key {
            a[j + 1] = a[j]
            j -= 1
        }
        a[j + 1] = key
    }
    return a
}

func mergeSort(_ a: [Int]) -> [Int] {
    if a.count <= 1 { return a }
    let mid = a.count / 2
    let left = mergeSort(Array(a[..<mid]))
    let right = mergeSort(Array(a[mid...]))
    var out: [Int] = []
    var i = 0, j = 0
    while i < left.count && j < right.count {
        if left[i] <= right[j] {
            out.append(left[i])
            i += 1
        } else {
            out.append(right[j])
            j += 1
        }
    }
    out += left[i...]
    out += right[j...]
    return out
}

func quickSort(_ a: [Int]) -> [Int] {
    guard let pivot = a.first else { return [] }
    let rest = a.dropFirst()
    return quickSort(rest.filter { $0 < pivot }) + [pivot] + quickSort(rest.filter { $0 >= pivot })
}

// Ownership: Swift copies here; rustyswift moves, so the program says `copy` (valid Swift 5.9+ on locals).
func run() {
    let data = [38, 27, 43, 3, 9, 82, 10, 3]
    print(insertionSort(copy data))
    print(mergeSort(copy data))
    print(quickSort(copy data))
    let sorted = mergeSort(copy data)
    print(binarySearch(copy sorted, 43), binarySearch(copy sorted, 5))
    print(sorted == data.sorted())
}

run()
