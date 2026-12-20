// error: top-level code variables cannot have a global actor
@MainActor var counter = 0
func work() async {}
await work()
