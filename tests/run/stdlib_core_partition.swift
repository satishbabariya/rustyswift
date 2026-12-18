// `partition(by:)` comes from `stdlib/Partition.swift` (written in RustySwift, the crate
// `rustyswift_core`), with Swift's algorithm and so Swift's order of the elements afterwards.
var xs = [10, 3, 8, 1, 7, 2, 9]
let p = xs.partition(by: { $0 > 5 })
print(p, xs)
print(xs[..<p].allSatisfy { $0 <= 5 }, xs[p...].allSatisfy { $0 > 5 })

var empty: [Int] = []
print(empty.partition(by: { $0 > 0 }), empty)

var allIn = [1, 2, 3]
print(allIn.partition(by: { _ in true }), allIn)
var noneIn = [1, 2, 3]
print(noneIn.partition(by: { _ in false }), noneIn)

struct Task {
    var name: String
    var done: Bool
}
var tasks = [Task(name: "a", done: true), Task(name: "b", done: false), Task(name: "c", done: true), Task(name: "d", done: false)]
let firstDone = tasks.partition(by: { $0.done })
print(firstDone, tasks.map { $0.name })

var words = ["pear", "fig", "banana", "kiwi", "apple"]
let long = words.partition { $0.count > 4 }
print(long, words)
