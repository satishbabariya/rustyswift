// A class has no memberwise initializer: `Solo(name:)` on a class that declares no `init` is an
// error about the call, not about the class's hidden self-pointer field.
// error: no initializer of `Solo` takes these arguments
// not-error: __rustyswift_self
final class Solo {
    let name = "solo"
}
let s = Solo(name: "a")
print(s.name)
