// error: a public '@TaskLocal' of a library is not supported yet
// error-at: trace.swift:5
// not-error: needs a type annotation
public enum Context {
    @TaskLocal public static var request: String = "none"
}
