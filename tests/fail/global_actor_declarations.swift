// A global actor must provide its `shared` instance. Top-level code that does not await is
// nonisolated (SE-0343). Top-level code that awaits runs on the main actor, and then its
// variables cannot have a global actor. The messages are Swift's.
// error: type 'Bad' does not conform to protocol 'GlobalActor'
// error: main actor-isolated var 'counter' can not be referenced from a nonisolated context
// error: call to main actor-isolated global function 'tick()' in a synchronous nonisolated context
@globalActor actor Bad {}
@MainActor var counter = 0
@MainActor func tick() {}
print(counter)
tick()
