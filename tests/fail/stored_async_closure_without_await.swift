// error: expression is 'async' but is not marked with 'await'
// error: 'async' call in a function that does not support concurrency
// not-error: Future
// not-error: Pin
// A stored async closure is called like an async function: with `await`, from async code.
struct Job {
    var run: () async -> Int
}
let job = Job(run: { 1 })
let x = job.run()
print(x)
func total(_ jobs: [Job]) -> Int {
    jobs[0].run()
}
