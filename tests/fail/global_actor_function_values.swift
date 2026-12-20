// error: call to main actor-isolated parameter 'update' in a synchronous nonisolated context
// error: call to main actor-isolated let 'refresh' in a synchronous nonisolated context
// error: call to global actor 'Storage'-isolated function in a synchronous nonisolated context
// error: expression is 'async' but is not marked with 'await'
// Calls through values of a global-actor function type are isolated like calls of isolated
// functions.
@globalActor actor Storage { static let shared = Storage() }
struct Hooks {
    var save: @Storage () -> Void
}
let refresh: @MainActor () -> Int = { 1 }
func apply(_ update: @MainActor () -> Void, hooks: Hooks) {
    update()
    _ = refresh()
    hooks.save()
}
func later(_ update: @MainActor () -> Void) async {
    update()
}
