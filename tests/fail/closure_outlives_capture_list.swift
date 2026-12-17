// error: to give the closure its own `label`, capture it: `{ [label] in … }`
// not-error: move
// A closure that outlives its function borrows nothing: the help names Swift's capture list,
// not Rust's `move` keyword (#427).
func start() -> std.thread.JoinHandle<String> {
    let label = "worker"
    return std.thread.Builder.new().spawn {
        label + "!"
    }.unwrap()
}
print(start().join().unwrap())
