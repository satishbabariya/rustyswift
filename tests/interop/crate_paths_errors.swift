// A Rust function that takes `&T` gets the value lent when rustc finds it needs a borrow (#427):
// only the program's other errors are reported, in rustyswift's own terms.
import serde

@derive(Serialize)
struct Point {
    var x: Int
}

let p = Point(x: 1)
// not-error: pass `borrow p`
print(serde_json.to_string(p).unwrap())
// a `String` passed where the function takes `&str` is lent to it (#427): no error
let json = "{}"
// not-error: from_str(json)
// not-error: expected `String`, found `String`
let v: serde_json.Value = serde_json.from_str(json).unwrap()
// error: expected `Int`, found `Point`
let n: Int = p
