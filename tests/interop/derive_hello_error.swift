// A derive's error spanned at its input points at the member in the rustyswift source.
import derive_hello

@derive(HelloMacro)
struct Config {
    var name: String
    var forbidden: Int
}
print(Config.hello_macro())
// error: HelloMacro: a member may not be called `forbidden`
// error: derive_hello_error.swift:7:5
// not-error: rustyswift-stub
// not-error: panicked
