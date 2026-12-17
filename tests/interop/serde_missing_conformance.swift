// A field whose type is not Serialize: the error names the field in the rustyswift source.
import serde

struct Secret {
    var key: String
}

@derive(Serialize)
struct Account {
    var name: String
    var secret: Secret
}
print("unreachable")
// error: type `Secret` does not conform to protocol
// error: serde_missing_conformance.swift:8:1
// error: var secret: Secret
// not-error: rustyswift-stub
// not-error: panicked
