// A Rust function that takes `&T` needs `borrow`; rustyswift says so in its own terms.
import serde

@derive(Serialize)
struct Point {
    var x: Int
}

let p = Point(x: 1)
// error: this function takes a borrow: pass `borrow p`
print(serde_json.to_string(p).unwrap())
// a `String` passed where the function takes `&str` is lent to it (#427): no error
let json = "{}"
// not-error: from_str(json)
// not-error: expected `String`, found `String`
let v: serde_json.Value = serde_json.from_str(json).unwrap()
