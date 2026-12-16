// `for` over a task group without `await` says what Swift says (#317).
let total = await withTaskGroup(of: Int.self) { group in
    for i in 1...3 { group.addTask { i } }
    var s = 0
    for v in group { s += v }
    return s
}
print(total)
// error: for-in loop requires `TaskGroup<Int>` to conform to `Sequence`
// error: did you mean to use `for await`?
// not-error: ForIn
