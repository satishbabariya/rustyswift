// A stream's buffering policy and `onTermination`, misused. The messages are Swift's.
// error: type 'AsyncStream<Int>.Continuation.BufferingPolicy' has no member 'bufferingLatest'
// error: contextual closure type '@Sendable (AsyncStream<Int>.Continuation.Termination) -> Void' expects 1 argument, but 2 were used in closure body
// error: cannot assign value of type 'Int' to type '@Sendable (AsyncStream<Int>.Continuation.Termination) -> Void'
// error: type 'AsyncThrowingStream<String, any Error>.Continuation.BufferingPolicy' has no member 'dropOldest'
// error: `.bufferingOldest` takes the buffer's limit
// not-error: is not supported
let (s, c) = AsyncStream.makeStream(of: Int.self, bufferingPolicy: .bufferingLatest(2))
c.onTermination = { a, b in print(a, b) }
c.onTermination = 5
let t = AsyncThrowingStream(String.self, bufferingPolicy: .dropOldest) { c in c.finish() }
let u = AsyncStream(Int.self, bufferingPolicy: .bufferingOldest) { c in c.finish() }
