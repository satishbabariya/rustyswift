enum Context {
    @TaskLocal static var request: String = "none"
}

public func currentRequest() -> String {
    Context.request
}

public func handle(_ request: String, _ body: () async -> Void) async {
    await Context.$request.withValue(request) {
        await body()
    }
}
