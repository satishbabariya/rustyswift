// error: '@TaskLocal' can only be applied to 'static' property, or global variables
// error: cannot assign to property: 'level' is a get-only property
// error: a task-local's `$` projection can only be used to call `withValue(_:operation:)`
// error: a global '@TaskLocal' variable is not supported yet
// error: 'async' call in a function that does not support concurrency
// not-error: Future
// not-error: with_task_local
struct Request {
    @TaskLocal var id: Int = 0
}
enum Log {
    @TaskLocal static var level: Int = 0
}
Log.level = 3
let projection = Log.$level
@TaskLocal var traceID: String = "none"
func load() async -> Int { 1 }
func syncCaller() -> Int {
    Log.$level.withValue(1) { await load() }
}
