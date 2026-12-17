// error: mutation of captured var 'count' in concurrently-executing code
// not-error: Future
func run() async {
    var count = 0
    let t = Task {
        count += 1
    }
    await t.value
    print(count)
}
await run()
