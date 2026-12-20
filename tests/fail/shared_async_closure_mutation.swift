// error: mutation of captured var 'n' in concurrently-executing code
// not-error: `Fn` closure
// An `@escaping` async closure that tasks call may run concurrently with itself, so it
// cannot mutate what it captured (as a `@Sendable` closure cannot).
func twice(_ op: @escaping () async -> Int) async -> Int {
    let t = Task { await op() }
    return await t.value + (await op())
}
var n = 0
print(await twice {
    n += 1
    return n
})
