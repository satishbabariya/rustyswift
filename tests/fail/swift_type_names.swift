// error: expected `String`, found `[Int]`
// error: expected `Double`, found `[String: Int]`
// error: expected `Int`, found `Int?`
// error: expected `Int32`, found `UInt8`
// error: force-unwrap it with `!`
// error: let b: Int = a!
// error: convert it with `Int32(…)`
// error: let v: Int32 = Int32(u)
// not-error: Vec<
// not-error: std::
// not-error: i64
// not-error: Option
// not-error: HashMap
// not-error: HashSet
// not-error: u8
// not-error: i32
// not-error: .expect(
// not-error: .into()
// not-error: expected struct
// not-error: found enum
// not-error: rustc --explain
let xs: [Int] = [1, 2, 3]
let s: String = xs
let d: [String: Int] = ["a": 1]
let n: Double = d
let a: Int? = 5
let b: Int = a
let u: UInt8 = 3
let v: Int32 = u
