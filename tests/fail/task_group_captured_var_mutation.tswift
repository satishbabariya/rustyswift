// error: mutation of captured var 'hits' in concurrently-executing code
func f(_ n: Int) async -> Int { n }
func count() async -> Int {
    var hits = 0
    await withTaskGroup(of: Void.self) { group in
        group.addTask {
            hits += await f(1)
        }
    }
    return hits
}
print(await count())
