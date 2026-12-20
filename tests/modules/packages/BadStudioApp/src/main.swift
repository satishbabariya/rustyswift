import Studio

// error: call to main actor-isolated initializer 'init()' in a synchronous nonisolated context
// error: call to main actor-isolated instance method 'draw' in a synchronous nonisolated context
// error: call to main actor-isolated global function 'render' in a synchronous nonisolated context
// not-error: 'kind()'
// not-error: 'describe'
func sketch(_ c: Canvas) -> String {
    let fresh = Canvas()
    c.draw("x")
    _ = fresh.kind()
    return render(c) + describe(1)
}
