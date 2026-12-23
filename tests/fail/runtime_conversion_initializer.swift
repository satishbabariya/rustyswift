// `Character(n)` with an `Int`: rustc's "the trait `From<i64>` is not implemented", with its
// list of `From` impls (the runtime's own types among them), is Swift's "no exact matches in
// call to initializer".
// error: no exact matches in call to initializer of `Character`
// error: `Character(_:)` does not take a `Int`
// not-error: rustyswift_rt
// not-error: implements trait
let n = 65
let c = Character(n)
print(c)
