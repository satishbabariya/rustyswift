// A closure passed as a Rust `str` pattern sees `Character`s and must return a `Bool`: the errors
// say so in Swift's terms (#427)
let s = "ab"
print(s.find { $0.uppercased() })
print(s.find { $0.isNumbr })
print(s.find { (n: Int) in n > 1 })
// error: expected `Bool`, found `String`
// error: no method named `isNumbr` found for type `Character`
// error: type `{closure@
// error: does not conform to protocol `Pattern`
// not-error: char_pattern
// not-error: rustyswift_rt
// not-error: }: Pattern
