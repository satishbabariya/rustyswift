// flags: -swift-version 6
// A task group's child type must be Sendable: an unconstrained generic parameter (or a class
// that is not Sendable) is reported at `withTaskGroup`, at each use of the group and at a
// `for await` over it, as swiftc reports it, before region isolation would look at the closures
// (conformance program 214).
// error: type 'R' does not conform to the 'Sendable' protocol
// error: consider making generic parameter 'R' conform to the 'Sendable' protocol
// error: task_group_child_not_sendable.swift:18:11
// error: task_group_child_not_sendable.swift:20:19
// error: task_group_child_not_sendable.swift:22:9
// error: type 'Box' does not conform to the 'Sendable' protocol
// error: class 'Box' does not conform to the 'Sendable' protocol
// error: task_group_child_not_sendable.swift:29:39
// not-error: passing closure as a 'sending' parameter
final class Box { var v = 0 }
func parallelMap<T, R>(_ items: [T], _ transform: @escaping @Sendable (T) async -> R) async -> [R] {
    var slots: [R?] = Array(repeating: nil, count: items.count)
    await withTaskGroup(of: (Int, R).self) { group in
        for (i, item) in items.enumerated() {
            group.addTask { (i, await transform(item)) }
        }
        for await (i, r) in group {
            slots[i] = r
        }
    }
    return slots.map { $0! }
}
func boxes() async -> Int {
    await withTaskGroup(of: Box.self) { group in
        group.addTask { Box() }
        var n = 0
        for await b in group { n += b.v }
        return n
    }
}
print(await parallelMap([1, 2], { $0 * 2 }), await boxes())
